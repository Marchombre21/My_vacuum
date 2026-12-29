# Utiliser ROS 2

## Les mots de base
    Un robot ROS, c'est plusieurs petits programmes qui se parlent.
    - Nœud : un programme qui fait une seule chose (imu_bridge lit l'ESP32, odom_maker calcule
      la position, rplidar_node lit le lidar).
    - Topic : un canal nommé où les nœuds publient et écoutent des messages (/joint_states, /scan).
    - Paramètre : un réglage donné à un nœud au démarrage (port, ticks_per_rev).
    - Package : un dossier qui regroupe des nœuds ou des fichiers launch.

## ros2 run : démarrer un seul nœud
        ros2 run aspi_imu_bridge imu_bridge --ros-args -p ticks_per_rev:=1
    - aspi_imu_bridge : le package
    - imu_bridge : le nœud à démarrer
    - --ros-args : « ce qui suit, ce sont des réglages ROS »
    - -p nom:=valeur : un paramètre (remettre -p devant chacun)
    Pratique pour tester une seule chose, comme les encodeurs avec le bridge.

## ros2 launch : démarrer plusieurs nœuds déjà réglés
        ros2 launch aspi_bringup robot.launch.py esp_port:=/tmp/esp_bridge
    - aspi_bringup : le package
    - robot.launch.py : le fichier qui liste les nœuds à démarrer et leurs réglages
    - nom:=valeur : un argument du fichier launch (sans -p). Voir ceux qui existent :
      ros2 launch aspi_bringup robot.launch.py --show-args
    robot.launch.py démarre 5 nœuds : le bridge, l'odométrie, le lidar, slam_toolbox et
    robot_state_publisher (la description du robot). Avec run, il faudrait un terminal pour chacun.
    Ne pas lancer le bridge avec run en même temps : deux programmes ne peuvent pas lire
    correctement le même port série.

## Les valeurs par défaut
    Un paramètre ou un argument non précisé prend sa valeur par défaut, écrite dans le code.
    Le launch envoie toujours sa propre valeur au nœud : c'est donc le défaut de robot.launch.py
    (esp_port) qui compte avec launch, et celui de imubridge.py (port) avec run.

## Regarder ce qui se passe
    - ros2 node list                    : quels nœuds tournent ?
    - ros2 topic list                   : quels topics existent ?
    - ros2 topic echo /odom             : que contiennent les messages ? (--once : un seul)
    - ros2 topic hz /scan               : combien de messages par seconde ?
    - ros2 param get /imu_bridge port   : quelle valeur a ce paramètre ?

# Aspi_imu_bridge

## Struct.unpack (ou pack)

    '>7h' : la recette de décodage
    struct.unpack reçoit une suite d'octets, et cette petite chaîne lui explique comment les découper et les transformer en nombres.
    Elle se lit en trois morceaux :

### h : « un entier sur 2 octets, avec signe »
    Chaque mesure de ton MPU fait 2 octets : c'est un i16 côté Rust. 2 octets permettent d'écrire des nombres de −32 768 à +32 767.
    Le h minuscule dit « avec signe », c'est-à-dire que les nombres peuvent être négatifs. C'est indispensable : quand le robot tourne dans l'autre sens,
    le gyroscope donne une valeur négative. (H majuscule voudrait dire « sans signe », de 0 à 65 535, et les valeurs négatives seraient mal lues.)

### 7 : « sept fois 
    Tu as 7 mesures : accel X/Y/Z, température, gyro X/Y/Z. Donc 7h signifie « 7 entiers de 2 octets », soit 14 octets en tout.
    C'est exactement ce que contient self.buffer[2:16] (de la case 2 à la case 15, ça fait 14). unpack exige que le compte tombe juste.
    Avec un octet de plus ou de moins, il refuse et plante.
    Il te renvoie les 7 nombres dans l'ordre. C'est pour ça que tu peux écrire accel_x, accel_y, ..., gyro_z = ..., et que l'ordre de tes
    noms doit correspondre à l'ordre des registres du MPU.

### > : « l'octet de poids fort en premier » (big‑endian)
    Un nombre sur 2 octets est coupé en deux morceaux : un « gros » et un « petit ». Prenons 1000. En hexa, ça s'écrit 03 E8 :
    - 03 est l'octet de poids fort, celui qui compte pour beaucoup (3 × 256 = 768) ;
    - E8 est l'octet de poids faible (232).
    - 768 + 232 = 1000.

# Matériel

## Encodeurs des roues (fils jaune et vert)

    À l'arrière de chaque moteur, il y a un petit disque aimanté et deux capteurs magnétiques (capteurs à effet Hall).
    Chaque fois qu'un pôle de l'aimant passe devant un capteur, il envoie une impulsion : 11 impulsions par tour du moteur.

### Quadrature : savoir dans quel sens tourne la roue
    Les deux capteurs (canal A = jaune, canal B = vert) sont légèrement décalés : l'un voit l'aimant un peu avant l'autre.
    - A change avant B : la roue tourne dans un sens.
    - B change avant A : elle tourne dans l'autre sens.
    Le compteur matériel de l'ESP32 (PCNT) fait ce raisonnement tout seul : il ajoute 1 dans un sens, retire 1 dans l'autre.

### ×4 : quatre fois plus de précision
    Chaque impulsion a un front montant (le signal passe de 0 à 1) et un front descendant (de 1 à 0), sur chacun des deux canaux.
    En comptant tous les fronts : 11 × 4 = 44 comptes par tour de moteur.

### Du moteur à la roue : le rapport de réduction
    Les engrenages ralentissent la rotation : avec un rapport de 1/30, le moteur fait 30 tours pendant que la roue en fait 1.
    Comptes par tour de roue = 44 × rapport.  (Mon rapport : encore inconnu.)
    Tour de roue = π × 65 mm ≈ 204 mm (π ≈ 3,14 : le nombre qui passe de la largeur d'un cercle à son tour complet).
    Exemple avec un rapport de 30 : 44 × 30 = 1320 comptes par tour, donc 204 ÷ 1320 ≈ 0,15 mm par compte.

### Alimentation (fils bleu et noir)
    En 3,3 V et pas en 5 V : les signaux montent à peu près à la tension d'alimentation, et les broches de l'ESP32 supportent 3,3 V au maximum.

## Driver de moteurs L298N

    L'ESP32 ne peut pas alimenter un moteur par ses broches : il donne des ordres au L298N, qui envoie le courant de la batterie aux moteurs.
    Un module pilote 2 moteurs : moteur gauche sur OUT1/OUT2, moteur droit sur OUT3/OUT4 (fils rouge et blanc).

### Les entrées (venant de l'ESP32)
    - IN1/IN2 : le sens du moteur A (IN1=1, IN2=0 → un sens ; IN1=0, IN2=1 → l'autre ; les deux à 0 → arrêt).
    - IN3/IN4 : pareil pour le moteur B.
    - ENA/ENB : la vitesse. On enlève le cavalier de ENA/ENB et on y envoie un signal PWM : l'ESP32 allume et éteint
      très vite ; allumé la moitié du temps = environ la moitié de la vitesse.
    Le 3,3 V de l'ESP32 suffit pour ces entrées.

### Le régulateur 78M05 et son cavalier
    - Cavalier en place et batterie jusqu'à 12 V : la carte fabrique elle-même son 5 V, et la borne « +5V » est une SORTIE.
      Ne jamais y brancher une autre alimentation 5 V dans ce cas.
    - Batterie au-dessus de 12 V : enlever le cavalier et fournir le 5 V soi-même sur cette borne.

### À savoir
    - Le L298N « mange » environ 2 V : avec une batterie de 12 V, les moteurs reçoivent environ 10 V. Cette perte se transforme en chaleur.
    - La masse (GND) doit être commune entre la batterie, le L298N et l'ESP32, sinon les ordres ne sont pas compris.

# Odométrie

    But : savoir où est le robot (x, y en mètres) et vers où il regarde (θ, « thêta », en radians), par rapport au départ.
    x = devant au départ, y = à gauche, θ positif = tourné vers la gauche.
    Un tour = 2π ≈ 6,28 rad, un demi-tour = π, un quart de tour = π/2.
    Principe : à chaque message, calculer le petit déplacement depuis le message précédent et l'ajouter (comme compter ses pas).

## 1. De l'angle de la roue à la distance
    distance = angle (rad) × rayon de la roue   (rayon = 0,0325 m)
    Un tour (2π rad) fait avancer du périmètre (2π × rayon), donc 1 rad fait avancer de 1 × rayon.

## 2. Ne garder que ce qui a changé
    /joint_states donne l'angle total depuis le démarrage : faire la différence avec l'angle du message précédent.
    Premier message : on mémorise seulement, sans calculer.

## 3. Avance et rotation
    d  = (d_gauche + d_droite) / 2              → l'avance du centre (la moyenne)
    Δθ = (d_droite − d_gauche) / écartement     → la rotation (Δ = « le petit changement de »)
    Pourquoi : en tournant sur place, chaque roue fait un cercle de rayon écartement/2 autour du centre,
    et angle = distance ÷ rayon (l'étape 1 à l'envers).
    Exemples (écartement 0,20 m) : 1 cm / 1 cm → tout droit ; −1 cm / 1 cm → tourne sur place de 0,1 rad (≈ 6°) à gauche.
    Un écartement faux n'abîme pas les lignes droites, seulement les virages.

## 4. Répartir l'avance entre x et y
    Δx = d × cos(θ)      Δy = d × sin(θ)       (math.cos et math.sin en Python)
    cos et sin = la part de l'avance qui va vers x et celle qui va vers y :
    θ = 0 → tout sur x ; θ = π/2 (90°) → tout sur y ; θ = π/4 (45°) → 0,707 de chaque ; θ = π → on recule sur x.

            y (gauche)
            ▲
            │        ● arrivée
            │       ╱│
            │    d ╱ │ Δy = d × sin(θ)
            │     ╱  │
            │    ╱ θ │
            │   ●────┘
            │ départ  Δx = d × cos(θ)
            └──────────────────► x (devant au départ)

    On connaît la distance d et la direction θ ; la carte veut « combien en x » et « combien en y ».
    cos(θ) et sin(θ) sont des fractions entre −1 et 1 : multipliées par d, elles donnent ces deux morceaux.

    | Le robot regarde…        | θ         | cos | sin  | pour 1 m parcouru        |
    |--------------------------|-----------|-----|------|--------------------------|
    | droit devant (le départ) | 0         | 1   | 0    | +1 m en x                |
    | en diagonale             | π/4 (45°) | 0,71 | 0,71 | +0,71 m en x et en y    |
    | à gauche                 | π/2 (90°) | 0   | 1    | +1 m en y                |
    | en arrière               | π (180°)  | −1  | 0    | −1 m en x (on recule)    |

    Pourquoi 0,71 et pas 0,5 en diagonale : traverser une pièce carrée en biais sur 1 m ne fait avancer
    que de 71 cm le long de chaque mur (le biais est plus court que « un mur puis l'autre »).
    math.cos et math.sin attendent des radians : rien à convertir, tout le projet est déjà en radians.

    Plus précis : utiliser la direction du milieu du mouvement, θ + Δθ/2, dans cos et sin
    (pendant ce petit trajet, le robot a un peu tourné : on prend la moyenne entre la direction du début et celle de la fin).
    Puis : x += Δx, y += Δy, θ += Δθ.

## 5. Les vitesses
    dt = temps du message − temps du message précédent (prendre header.stamp, pas l'heure de réception)
    vitesse avant = d / dt (m/s), vitesse de rotation = Δθ / dt (rad/s).

## Ce qu'on publie
    - nav_msgs/Odometry sur /odom : repère « odom » (le départ), qui décrit « base_link » (le robot).
    - La transformation TF odom → base_link, avec les mêmes x, y, θ (utilisée par RViz et slam_toolbox).
    - L'angle est rangé dans un « quaternion » (4 nombres pour une orientation en 3D). Robot à plat :
      x = 0, y = 0, z = sin(θ/2), w = cos(θ/2).
      Le θ/2 vient de la définition du quaternion (maths avancées) : à prendre comme une recette.
      Vérification : θ = 0 (cap de départ) → z = 0, w = 1 ; θ = π (demi-tour) → z = 1, w = 0.
      Piège : inverser sin et cos donne z = 1, w = 0 au départ, donc un robot vu à l'envers (déjà arrivé une fois dans le TF).
      Astuce : calculer (z, w) dans une seule fonction utilisée par /odom et par le TF, pour qu'ils ne puissent pas se contredire.

## Test avec fake_esp32.py
    +5 impulsions par paquet sur chaque roue → 5 / 1980 × 2π ≈ 0,0159 rad → × 0,0325 ≈ 0,5 mm par paquet.
    Les deux roues pareilles → ligne droite : x grandit d'environ 5 cm/s, y et θ restent à 0.

## Limite
    Les petites erreurs (patinage, écartement approximatif) s'additionnent : l'odométrie seule dérive.
    L'IMU (robot_localization) et le lidar (slam_toolbox) corrigeront plus tard.

# USB et liaison série

## La liaison série
    On envoie les bits un par un, l'un après l'autre, sur un seul fil. Exemple : l'UART ESP32 → Pi.
    - TX (j'envoie) d'un côté, branché sur RX (je reçois) de l'autre.
    - GND commun : la référence pour savoir ce qui est « haut » (1) ou « bas » (0).
    - Vitesse convenue à l'avance (baud rate, en bits par seconde) : pas d'horloge partagée,
      chacun compte le temps de son côté. Vitesses différentes → charabia.
    Simple et robuste, mais elle ne sait pas qui est au bout, ne relie que deux appareils
    et n'apporte pas d'alimentation.

## L'USB
    - Un chef, l'« hôte » (le Pi, le PC), et des appareils branchés dessus (plusieurs, via un hub).
    - Au branchement, l'hôte demande « qui es-tu ? » ; l'appareil donne sa carte d'identité
      (fabricant, modèle, numéro de série, type : clavier, clé USB, port série…). C'est l'« énumération ».
    - Linux charge alors le bon pilote (driver), le programme qui sait parler à ce type d'appareil.
    - Le câble apporte aussi du 5 V.

## Le convertisseur USB-série
    Le lidar ne parle qu'en série. Une petite puce (souvent une CP2102 chez Slamtec) fait l'interprète :
    côté USB elle dit « je suis un port série », côté lidar elle envoie/reçoit les bits sur TX/RX.
    Linux crée un fichier /dev/ttyUSB0 : le nœud rplidar lit et écrit dedans comme dans un port série
    ordinaire (d'où les paramètres serial_port et serial_baudrate).
    Le baud rate est fixé par le firmware de chaque modèle : C1 = 460800 (voir rplidar/launch/).
    La carte ESP32 a la même sorte de puce (CP2102 ou CH340) à côté de son port USB : c'est par là
    que passent le flashage et les logs (UART0). Branchée en USB sur le Pi, même juste pour
    l'alimenter, elle devient donc un deuxième /dev/ttyUSB*.
    (L'UART2 câblée sur les broches GPIO du Pi est une autre liaison : /dev/ttyAMA0.)

## Pourquoi /dev/serial/by-id/ plutôt que /dev/ttyUSB<numéro>
    Linux donne les numéros dans l'ordre où il découvre les appareils : le premier trouvé est ttyUSB0.
    Cet ordre peut changer d'un démarrage à l'autre, ou après un débranchement/rebranchement.
    → un jour le lidar est ttyUSB0, le lendemain ttyUSB1, et le nœud parle à l'ESP32 par erreur.
    Dans /dev/serial/by-id/, Linux (service udev) crée un raccourci nommé d'après la carte d'identité USB :
        /dev/serial/by-id/usb-Silicon_Labs_CP2102N_..._a1b2c3d4-if00-port0 -> ../../ttyUSB1
    Le nom reste le même pour un appareil donné, seule la flèche change. Voir : ls -l /dev/serial/by-id/
    Piège : deux puces du même modèle ne diffèrent que par le numéro de série, et certaines (CH340)
    n'en ont pas → même nom. Alors utiliser /dev/serial/by-path/ (nommé d'après le port USB physique
    du Pi : marche tant qu'on ne change pas les câbles de prise).

# Lidar et SLAM
    Chaîne : rplidar_node → /scan → slam_toolbox → /map.
    slam_toolbox lit aussi les TF odom → base_link (odométrie : où est à peu près le robot)
    et base_link → laser (URDF : où est le lidar sur le robot). Il publie /map et la TF map → odom.

## Ce que publie rplidar : sensor_msgs/LaserScan
    Le lidar tourne ~10 fois par seconde et mesure une distance dans plein de directions par tour.
        header.frame_id = "laser"     mesures faites depuis le repère "laser"
        angle_min       = -3.14       angle de la 1re mesure (radians, -π = derrière)
        angle_increment = 0.0123      écart d'angle entre deux mesures
        range_min / range_max         distances en dessous / au-dessus desquelles on ignore
        ranges = [2.31, 2.30, inf, 0.85, ...]   une distance en mètres par direction
    C'est une simple liste de distances. L'angle d'une mesure se déduit de sa place dans la liste :
        angle de la mesure n° i = angle_min + i × angle_increment
    inf = rien vu dans cette direction (trop loin, ou surface qui ne renvoie pas le laser).
    rplidar_ros transforme peu : il reçoit les octets du lidar par l'USB (comme le bridge avec
    les paquets de l'ESP32) et range les distances dans cette liste.
    Voir : ros2 topic echo /scan --once

## Ce que fait slam_toolbox
    SLAM = localisation et cartographie en même temps : pour dessiner la carte il faut savoir où est
    le robot, et pour savoir où est le robot il faut la carte. Il fait les étapes suivantes à chaque scan.

### 1. Des distances aux points
    Chaque (angle, distance) devient un point : x = distance × cos(angle), y = distance × sin(angle)
    (même cos/sin que l'odométrie). Un scan devient un « dessin en pointillés » des murs autour du
    lidar, que les TF replacent là où est le robot.

### 2. Corriger la position du robot (scan matching)
    L'odométrie dérive (glissements, petites erreurs qui s'additionnent). slam_toolbox compare le
    nouveau dessin à ce qu'il connaît déjà, comme un papier calque qu'on décale et qu'on tourne un peu
    sur un dessin jusqu'à ce que les traits se superposent le mieux. Il essaie des petits décalages
    autour de ce que dit l'odométrie (correlation_search_space_resolution: 0.01 = pas de 1 cm) et garde
    la meilleure superposition comme position corrigée.

### 3. Garder des « photos » et fermer les boucles
    Il ne garde pas tous les scans : une photo seulement quand le robot a avancé de 0,5 m ou tourné
    de 0,5 rad (minimum_travel_distance / minimum_travel_heading), mémorisée avec sa position.
    Quand le robot revient dans un endroit déjà vu, il le reconnaît (do_loop_closing: true), voit
    qu'il s'est trompé de, par exemple, 20 cm sur le tour de la pièce, répartit cette erreur sur
    toutes les photos du trajet, et toute la carte se redresse d'un coup.

### 4. Fabriquer le tableau
    La carte est un quadrillage, comme du papier à petits carreaux. resolution: 0.05 → carreaux de
    5 cm × 5 cm. Une pièce de 10 m × 10 m = 200 × 200 = 40 000 carreaux.
    Pour chaque mesure, il trace le rayon laser du lidar jusqu'au point touché :
        L . . . . . . #
        L = lidar, . = carreau traversé (on a vu à travers : libre), # = carreau touché (obstacle)
    Pour chaque carreau il compte combien de fois il a été touché et combien de fois traversé, puis :
        touché ÷ (touché + traversé)
        9 touchés, 1 traversé  → 9/10  → obstacle
        0 touché, 30 traversés → 0/30  → libre
        jamais aucun rayon     → inconnu
    Ce vote fait qu'un objet vu une seule fois (une personne qui passe) ne laisse pas de trace durable.
    Le tableau est redessiné toutes les 5 s (map_update_interval: 5.0).

## Ce qu'il publie sur /map : nav_msgs/OccupancyGrid
        info.resolution = 0.05        taille d'un carreau (m)
        info.width      = 200         carreaux par ligne
        info.height     = 200         nombre de lignes
        info.origin     = (x, y, θ)   où est le carreau du coin, dans le repère "map"
        data = [-1, -1, 0, 0, 100, ...]   une valeur par carreau
    0 = libre, 100 = obstacle, -1 = inconnu (valeurs intermédiaires possibles, mais slam_toolbox
    publie surtout ces trois-là).
    Le tableau est mis à plat en une seule longue liste, ligne après ligne, comme on lit un livre :
        carreau (colonne c, ligne l) → position l × width + c
        ex. colonne 3 de la ligne 2 : 2 × 200 + 3 = 403
    RViz colorie chaque carreau : blanc = libre, noir = obstacle, gris = inconnu.
    Voir : ros2 interface show nav_msgs/msg/OccupancyGrid

## La TF map → odom
    slam_toolbox ne « déplace » pas le robot : le nœud d'odométrie continue de publier odom → base_link,
    avec sa dérive. slam_toolbox publie le décalage entre la carte et le repère de l'odométrie
    (« odom est décalé de 12 cm et tourné de 2° par rapport à la carte »).
    Chaîne complète : map → odom → base_link → laser. La position corrigée du robot sur la carte,
    c'est la combinaison des deux.
