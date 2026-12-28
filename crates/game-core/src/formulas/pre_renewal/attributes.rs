/// classic参照式で扱うbase statとBase Lvの範囲。
pub const CLASSIC_STAT_MIN: u8 = 1;
pub const CLASSIC_STAT_MAX: u8 = 99;
pub const CLASSIC_BASE_LEVEL_MIN: u8 = 1;
pub const CLASSIC_BASE_LEVEL_MAX: u8 = 99;

/// 固定Pre-RE statpoint tableでBase Lv 1にある初期status point。
pub const CLASSIC_INITIAL_STAT_POINTS: u16 = 48;

/// classic base statを`current_stat`から`target_stat`まで上げる費用を返す。
///
/// 値SからS+1への各段階は`1 + floor((S + 9) / 10)`点を使う。
/// classic base stat 1..=99の範囲を検証するが、actorが配分可能か、
/// 職別capを超えるかは判定しない。
pub fn stat_point_cost_to_raise(current_stat: u8, target_stat: u8) -> Option<u16> {
    if !(CLASSIC_STAT_MIN..=CLASSIC_STAT_MAX).contains(&current_stat)
        || !(current_stat..=CLASSIC_STAT_MAX).contains(&target_stat)
    {
        return None;
    }

    Some(
        (current_stat..target_stat)
            .map(|stat| 1 + u16::from(stat).div_ceil(10))
            .sum(),
    )
}

/// 現在のBase Lv `base_level`から次へ上がるときのstatus pointを返す。
/// 対応する現在Lvは1..=98。
pub fn base_level_stat_points_to_gain(base_level: u8) -> Option<u16> {
    if !(CLASSIC_BASE_LEVEL_MIN..CLASSIC_BASE_LEVEL_MAX).contains(&base_level) {
        return None;
    }

    Some(3 + u16::from(base_level) / 5)
}

/// Base Lv 1の初期48点を含む、指定Base Lv時点の累計status pointを返す。
pub fn total_base_stat_points_at_level(base_level: u8) -> Option<u16> {
    if !(CLASSIC_BASE_LEVEL_MIN..=CLASSIC_BASE_LEVEL_MAX).contains(&base_level) {
        return None;
    }

    let mut total = CLASSIC_INITIAL_STAT_POINTS;
    let mut level = CLASSIC_BASE_LEVEL_MIN;
    while level < base_level {
        total += base_level_stat_points_to_gain(level)?;
        level += 1;
    }
    Some(total)
}
