//! Pemetaan kunci ikon (disimpan di JSON) ke glyph Phosphor.

use egui_phosphor::regular as ph;

pub const CHOICES: [(&str, &str); 30] = [
    ("briefcase", ph::BRIEFCASE),
    ("wallet", ph::WALLET),
    ("gift", ph::GIFT),
    ("star", ph::STAR),
    ("coins", ph::COINS),
    ("food", ph::FORK_KNIFE),
    ("coffee", ph::COFFEE),
    ("car", ph::CAR),
    ("motorcycle", ph::MOTORCYCLE),
    ("plane", ph::AIRPLANE),
    ("education", ph::GRADUATION_CAP),
    ("book", ph::BOOK),
    ("game", ph::GAME_CONTROLLER),
    ("music", ph::MUSIC_NOTES),
    ("shopping", ph::SHOPPING_BAG),
    ("clothes", ph::T_SHIRT),
    ("health", ph::HEARTBEAT),
    ("sport", ph::BARBELL),
    ("bill", ph::RECEIPT),
    ("power", ph::LIGHTNING),
    ("internet", ph::WIFI_HIGH),
    ("phone", ph::DEVICE_MOBILE),
    ("home", ph::HOUSE),
    ("pet", ph::PAW_PRINT),
    ("laptop", ph::LAPTOP),
    ("monitor", ph::MONITOR),
    ("shield", ph::SHIELD_CHECK),
    ("camera", ph::CAMERA),
    ("target", ph::TARGET),
    ("dots", ph::DOTS_THREE),
];

pub fn glyph(key: &str) -> &'static str {
    CHOICES
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(ph::TAG, |(_, g)| g)
}

/// Warna yang bisa dipilih untuk kategori dan target.
pub const COLORS: [[u8; 3]; 12] = [
    [74, 144, 245],
    [52, 199, 123],
    [45, 190, 190],
    [142, 108, 240],
    [222, 92, 214],
    [236, 112, 172],
    [236, 90, 90],
    [245, 140, 66],
    [240, 180, 41],
    [150, 190, 60],
    [100, 116, 200],
    [140, 150, 170],
];
