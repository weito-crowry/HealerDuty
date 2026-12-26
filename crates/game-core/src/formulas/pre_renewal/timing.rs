/// `conf/battle/player.conf`にあるstandard class ASPD上限default。
pub const MAX_REFERENCE_ASPD: i16 = 190;

/// `status.hpp`の`MIN_ASPD = 8000` delay capから導くdefault下限。
pub const MIN_REFERENCE_ASPD: i16 = -200;

/// classicの表示ASPD値をinterval millisecondへ変換する。
///
/// このstandalone参照変換はjob、weapon、AGI/DEX、bonusの寄与を計算しない。
/// 固定rAthena Pre-RE経路はjob/weapon delayとstatから`amotion`を直接計算し、
/// ASPDを中間値に使わない。
pub fn classic_aspd_interval_milliseconds(aspd: i16) -> Option<u16> {
    if !(MIN_REFERENCE_ASPD..=MAX_REFERENCE_ASPD).contains(&aspd) {
        return None;
    }

    Some(((200 - i32::from(aspd)) * 20) as u16)
}
