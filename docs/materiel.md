# Matériel et mécanique d'Aspi

Les explications (quadrature, L298N, liaison série…) sont dans `ros2_ws/src/notes.md`. Ici : ce qu'on possède, les branchements, les mesures et les choix mécaniques.

## Câblage ESP32 → Raspberry Pi

Toujours câbler **le Pi éteint**.

| ESP32 | Raspberry Pi |
|---|---|
| TX2 (GPIO17) | broche 10 (GPIO15, RX) |
| GND | broche 6 (GND) |

- Utiliser TX2, pas TX0 (c'est l'UART de l'USB et des logs).
- Ne jamais relier les broches d'alimentation des deux cartes. L'ESP32 peut être alimenté par un port USB du Pi.
- Repérage : la broche 1 est du côté opposé aux ports USB/Ethernet, sur la rangée intérieure (pastille carrée dessous). Broches impaires à l'intérieur, paires au bord de la carte. **Les broches 2 et 4 sont en 5 V**, juste à côté de la 6. Schéma complet : pinout.xyz.

## Câblage sur l'ESP32

| Élément | GPIO |
|---|---|
| IMU SCL / SDA | 18 / 23 |
| Encodeur gauche A / B | 25 / 26 |
| Encodeur droit A / B | 32 / 33 |

## Moteurs des roues et encodeurs

- Moteurs à courant continu avec réducteur, 12 V, 130 tr/min à vide (kit générique, probablement type JGA25-370). Environ 0,44 m/s à vide, 0,3 à 0,35 m/s attendus sur le robot.
- Fils : rouge/blanc = moteur ; bleu/noir = alimentation de l'encodeur, **en 3,3 V** (pour ne pas abîmer l'ESP32) ; jaune/vert = voies A/B.
- Encodeur : 11 impulsions par tour de **moteur**, soit 44 comptes en ×4. Comptes par tour de roue = 44 × rapport de réduction.
- Rapport de réduction : **à mesurer**. Supposé 1:45, soit 1980 comptes par tour de roue et environ 0,1 mm par compte.
- Roue : Ø 67 mm mesuré avec le pneu, circonférence ≈ 210 mm.

### Mesurer le rapport de réduction

1. Brancher l'encodeur d'un moteur : GPIO25/26, 3,3 V, GND. Laisser rouge/blanc débranchés.
2. Lancer le bridge avec `ticks_per_rev:=1`, et attendre 2 s la fin de la calibration.
3. Noter `position` sur `/joint_states`, tourner la roue de 10 tours à la main, noter à nouveau.
4. Comptes = (position après − position avant) ÷ 2π. Rapport = comptes ÷ 440. `ticks_per_rev` = comptes ÷ 10.
5. Noter aussi dans quel sens de rotation la position augmente.

### Vérifier le passage de la limite du compteur (i16)

Le compteur matériel ne va que jusqu'à 32767, puis doit repartir de -32768. Vérifier que le total continue de grandir au-delà : environ 16,5 tours de roue à la main, ou le moteur branché directement sur la batterie (rouge/blanc) pendant environ 15 s.

## Pilote des moteurs

- Module L298N (Zua-YXJ-036, 2 achetés, un seul suffit pour les deux roues), 2 A par canal. Le 3,3 V de l'ESP32 suffit pour ses entrées.
- Laisser le cavalier du régulateur 78M05 en place (batterie de 11,1 à 12,6 V).
- Ne **pas** alimenter le Pi avec sa sortie 5 V (environ 0,5 A maximum, le Pi en demande 3).

## Alimentation

**Batterie** : 3S Li-ion, 11,1 V, 3000 mAh, 15C (environ 45 A maximum, 33 Wh), prise T (Deans) femelle, chargeur USB.
- Jamais de court-circuit. Charger seulement avec son chargeur et sous surveillance.
- Recharger vers 10,5 V, ne jamais descendre sous 9,9 V. Débrancher après usage : le convertisseur continue de la vider.
- Prévoir un fusible sur le + (au moins 10 A si un moteur d'aspiration est ajouté).

**Convertisseurs** QIQIAZI (lot de 5) : entrée 9 à 36 V par le bornier `VIN+`/`VIN-` **ou** la prise jack (une seule des deux), sortie **fixe 5,2 V**, 6 A, sur USB et bornier.

**Pi sur le robot** : batterie → prise T mâle → convertisseur → câble USB-A vers USB-C épais → Pi.
- Fil rouge = +, à vérifier au multimètre. Mesurer la sortie USB (5,0 à 5,25 V) avant le premier branchement du Pi.
- Le Pi 5 supposera une alimentation de 3 A, affichera un avertissement et limitera ses ports USB à 600 mA au total : suffisant pour l'ESP32 et le lidar (environ 300 mA). `usb_max_current_enable=1` dans `config.txt` lève la limite.
- Surveiller les sous-tensions avec `vcgencmd get_throttled` et `dmesg`. Câble prévu : celui du kit de démarrage.

**Pi sur l'établi** : alimentation officielle 27 W. Ne pas utiliser un chargeur de téléphone 1 A ni un port USB de PC. Le chargeur 5 V 2 A est trop juste.

**Multimètre** (Electraline 59007) : ne jamais toucher la batterie en position ampères (court-circuit).

**Autres** : cordons à prise T (3 mâles, 3 femelles, 14 AWG). Un Active Cooler pour le Pi a été suggéré, car il sera enfermé dans la coque (pas décidé).

## Aspiration (en attente)

La commande du moteur a été perdue ; le racheter n'est pas décidé. C'était un Whychstore brushless 60 W, 12 V, Ø 30 mm, 150 g (Amazon B0H1VFC1TP).
- Si on le rachète : mesurer la longueur et la forme de l'entrée et de la sortie d'air, compter les fils (un brushless a souvent sa propre carte de commande).
- Environ 5 A en 12 V : trop pour le L298N. Il faudrait un module MOSFET, ou l'entrée de commande de sa carte.
- Autonomie estimée avec l'aspiration : environ 25 min, contre plusieurs heures sans.

## Mécanique

Plan : `cad/aspi_layout.py` (tailles et positions en haut du fichier, mêmes axes que ROS, en mm).

- **Coque** ronde Ø 250, hauteur 150. L'implantation n'occupe qu'environ 90 mm : la baisser à 95–100 mm est prévu, une fois le moteur d'aspiration connu. Changer alors `BODY_H` dans `cad/aspi_layout.py` **et** `bodylen` dans l'URDF. Hauteur totale = coque + 42 mm de lidar.
- **Roues motrices** sur l'axe central, pour tourner sur place. Centre de chaque roue à 99,6 mm du milieu, soit environ 199 mm entre les deux (à mesurer une fois montées).
- **Moitié avant** : roulette (x ≈ 95), batterie (lourde, devant l'axe pour ne pas basculer en arrière), L298N et convertisseur sur le plancher. Pi, ESP32 et IMU (au centre, au-dessus de l'axe) sur un étage à z ≈ 70. Lidar centré sur le dessus.
- **Moitié arrière** : aspiration. Le bac à poussière est un tiroir qui sort par l'arrière (sa face arrière est un morceau de la paroi, tenu par aimants ou clip), environ 0,28 L. Le filtre est la paroi avant du bac. En le poussant, on le presse contre le moteur, à travers un joint en mousse. Trajet de l'air : fente près du sol → bac → filtre → moteur → intérieur → aérations. Pas de brosse.

### Plancher et roulette

- Plancher à z 16–19 mm. Les moteurs des roues descendent à 21 mm : 2 mm de jeu.
- Roulette pivotante montée **par le dessus** : platine de 26 × 22 × 1 mm vissée sur le plancher (4 trous espacés de 20 × 15 mm), pivot de Ø 19 dans un trou de Ø 20, 20 mm du sol au dessus de la platine. Cercle balayé ≈ Ø 32 ; partie pivotante haute de 12 à 13 mm.
- Avant d'imprimer : vérifier dans du carton que la roulette passe, inclinée, dans un trou de Ø 20.
- Il ne reste qu'environ 1,25 mm entre ce trou et les trous de vis (fragile). Préférer des inserts ou des vis autotaraudeuses : la roulette pourrait toucher des écrous sous le plancher.

### Tailles des pièces (mm)

| Pièce | Taille |
|---|---|
| Moteur de roue | Ø 25 × 69 |
| Roue | Ø 67 × 27 (Ø 68 dans le modèle) |
| Roulette | 22 × 27 × 20 |
| Lidar | 55 × 55 × 42 |
| Batterie | ~35 × 37 × 66 |
| Raspberry Pi | 88 × 57 × 18 |
| L298N | 43 × 43 × 27 |
| Convertisseur | 63 × 30 × 12 |
| ESP32 | 28 × 51 × 11 |
| IMU | 26 × 15 × 11 |

### FreeCAD (PC de la maison, sous Windows)

- Les modèles d'origine sont dans `C:\Users\User\Desktop\Modèles`, hors du dépôt. Ne jamais les modifier directement : en faire une copie.
- Ouvrir `aspi_layout.py` avec Fichier → Ouvrir, puis Macro → Exécuter (Ctrl+F6). Elle crée un nouveau document. Reste à vérifier le résultat à l'œil.
- Sans interface, depuis la racine du dépôt sous WSL (affiche les pièces qui se chevauchent et les positions pour l'URDF) :

```bash
macro="$(wslpath -w cad/aspi_layout.py)"
(cd /mnt/c && "/mnt/c/Program Files/FreeCAD 1.1/bin/freecadcmd.exe" "$macro")
```
