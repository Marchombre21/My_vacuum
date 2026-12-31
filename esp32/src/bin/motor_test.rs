//! Test de la roue gauche avec le L298N, roue en l'air.
//! 5 s d'arrêt, 2 s dans un sens, 2 s d'arrêt, 2 s dans l'autre sens, puis arrêt définitif.
//! Appuyer sur EN relance le test.
#![no_std]
#![no_main]

use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{
    DriveMode, Input, InputConfig, Level, Output, OutputConfig, Pull, interconnect::InputSignal,
};
use esp_hal::ledc::{
    LSGlobalClkSource, Ledc, LowSpeed,
    channel::{self, ChannelIFace},
    timer::{self, TimerIFace},
};
use esp_hal::pcnt::{
    Pcnt,
    channel::{CtrlMode, EdgeMode},
    unit::Unit,
};
use esp_hal::time::Rate;
use esp_println::println;

/// Pourcentage du temps où le moteur est alimenté (0 = arrêt, 100 = vitesse maximale).
const SPEED_PCT: u8 = 40;

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    loop {
        println!("{}", info);
        Delay::new().delay_millis(1000);
    }
}

esp_bootloader_esp_idf::esp_app_desc!();

#[esp_hal::main]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);
    let delay = Delay::new();

    // IN1 et IN2 choisissent le sens. Les deux à 0 : moteur arrêté.
    let mut in1 = Output::new(peripherals.GPIO22, Level::Low, OutputConfig::default());
    let mut in2 = Output::new(peripherals.GPIO21, Level::Low, OutputConfig::default());

    // ENA règle la vitesse. Le LEDC est le circuit de l'ESP32 qui fabrique le PWM tout seul :
    // ici, il allume et coupe ENA 1000 fois par seconde.
    let mut ledc = Ledc::new(peripherals.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);

    let mut pwm_timer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    pwm_timer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty10Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_khz(1),
        })
        .unwrap();

    let mut ena = ledc.channel(channel::Number::Channel0, peripherals.GPIO27);
    ena.configure(channel::config::Config {
        timer: &pwm_timer,
        duty_pct: 0,
        drive_mode: DriveMode::PushPull,
    })
    .unwrap();

    // Encodeur gauche, réglé comme dans main.rs.
    let enc_config = InputConfig::default().with_pull(Pull::Up);
    let left_a = Input::new(peripherals.GPIO25, enc_config);
    let left_b = Input::new(peripherals.GPIO26, enc_config);
    let pcnt = Pcnt::new(peripherals.PCNT);
    setup_quadrature(&pcnt.unit0, left_a.peripheral_input(), left_b.peripheral_input());

    // Affiche le compteur 5 fois par seconde pendant la durée demandée.
    let watch = |label: &str, seconds: u32| {
        for _ in 0..seconds * 5 {
            delay.delay_millis(200);
            println!("{} : compteur = {}", label, pcnt.unit0.value());
        }
    };

    watch("Arret", 5);

    in1.set_high();
    ena.set_duty(SPEED_PCT).unwrap();
    watch("Sens 1 (IN1)", 2);

    // On coupe toujours ENA avant de changer de sens.
    ena.set_duty(0).unwrap();
    in1.set_low();
    watch("Arret", 2);

    in2.set_high();
    ena.set_duty(SPEED_PCT).unwrap();
    watch("Sens 2 (IN2)", 2);

    ena.set_duty(0).unwrap();
    in2.set_low();
    watch("Arret", 1);

    println!("Test termine, moteur arrete. EN pour recommencer.");
    loop {
        delay.delay_millis(1000);
    }
}

fn setup_quadrature<const N: usize>(unit: &Unit<'_, N>, a: InputSignal, b: InputSignal) {
    unit.set_filter(Some(800)).unwrap();
    unit.clear();

    let ch0 = &unit.channel0;
    ch0.set_ctrl_signal(a.clone());
    ch0.set_edge_signal(b.clone());
    ch0.set_ctrl_mode(CtrlMode::Reverse, CtrlMode::Keep);
    ch0.set_input_mode(EdgeMode::Increment, EdgeMode::Decrement);

    let ch1 = &unit.channel1;
    ch1.set_ctrl_signal(b);
    ch1.set_edge_signal(a);
    ch1.set_ctrl_mode(CtrlMode::Reverse, CtrlMode::Keep);
    ch1.set_input_mode(EdgeMode::Decrement, EdgeMode::Increment);

    unit.resume();
}
