/// `conf/battle/player.conf`にあるstandard class ASPD上限default。
pub const MAX_REFERENCE_ASPD: i16 = 190;

/// `status.hpp`の`MIN_ASPD = 8000` delay capから導くdefault下限。
pub const MIN_REFERENCE_ASPD: i16 = -200;
/// `conf/battle/player.conf`のstandard PC既定ASPD上限。
pub const DEFAULT_MAX_PLAYER_ASPD: i16 = MAX_REFERENCE_ASPD;
/// `MIN_ASPD = 8000`から定まる最大攻撃delay（ms）。
pub const MAX_ATTACK_DELAY_MILLISECONDS: u32 = 8_000;
/// non-PC攻撃motion/delayのdefault下限（ms）。
pub const MIN_NON_PLAYER_ATTACK_DELAY_MILLISECONDS: u32 = 100;

/// Pre-RE PCのjob/weapon基礎delayとAGI/DEX補正後の時間。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerAttackTiming {
    /// 2000/10のclient scaleで表示する整数ASPD。
    pub displayed_aspd: i16,
    /// 攻撃animation motion（`amotion`、ms）。
    pub attack_motion_milliseconds: u32,
    /// 再攻撃delay（`adelay`、ms）。PCではmotionの2倍。
    pub attack_delay_milliseconds: u32,
}

/// Pre-RE通常monsterのcontent別入力から求めた攻撃時間。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NonPlayerAttackTiming {
    pub attack_motion_milliseconds: u32,
    pub attack_delay_milliseconds: u32,
}

/// 選択したjob/weapon基礎motionからstandard PCの時間を計算する。
///
/// `job_weapon_base_motion_milliseconds`は呼び出し側で引いた数値で、このAPIはjob/weapon
/// databaseを持たない。sourceと同じく`base * (4 * AGI + DEX) / 1000`を整数切捨てし、
/// standard PC default capを適用する。ASPDはcap後motionから作る表示値、実攻撃intervalは
/// `2 * motion`なので、表示値からintervalを戻すとASPD未満の精度を失う。
pub fn player_attack_timing(
    job_weapon_base_motion_milliseconds: u32,
    effective_agility: u32,
    effective_dexterity: u32,
) -> PlayerAttackTiming {
    let stat_factor = u128::from(effective_agility) * 4 + u128::from(effective_dexterity);
    let reduction = u128::from(job_weapon_base_motion_milliseconds) * stat_factor / 1_000;
    let raw_motion = i128::from(job_weapon_base_motion_milliseconds) - reduction as i128;
    let minimum_motion = u32::try_from(DEFAULT_MAX_PLAYER_ASPD / 2)
        .expect("default player ASPD cap produces nonnegative motion");
    let maximum_motion = MAX_ATTACK_DELAY_MILLISECONDS / 2;
    let attack_motion_milliseconds =
        raw_motion.clamp(i128::from(minimum_motion), i128::from(maximum_motion)) as u32;
    let attack_delay_milliseconds = attack_motion_milliseconds * 2;
    let displayed_aspd = 200 - attack_motion_milliseconds.div_ceil(10) as i16;

    PlayerAttackTiming {
        displayed_aspd,
        attack_motion_milliseconds,
        attack_delay_milliseconds,
    }
}

/// 独立したcontent入力からordinary non-PC monsterの攻撃時間を計算する。
///
/// monsterはPCのAGI/DEX式と表示ASPDを使わない。motionはdefaultの100ms以上、各delay fieldは
/// 共通上限8000ms以下とし、再攻撃delayをmotionより短くしない。
pub fn non_player_attack_timing(
    base_attack_motion_milliseconds: u32,
    base_attack_delay_milliseconds: u32,
) -> NonPlayerAttackTiming {
    let attack_motion_milliseconds = base_attack_motion_milliseconds.clamp(
        MIN_NON_PLAYER_ATTACK_DELAY_MILLISECONDS,
        MAX_ATTACK_DELAY_MILLISECONDS,
    );
    let attack_delay_milliseconds = base_attack_delay_milliseconds
        .clamp(attack_motion_milliseconds, MAX_ATTACK_DELAY_MILLISECONDS);
    NonPlayerAttackTiming {
        attack_motion_milliseconds,
        attack_delay_milliseconds,
    }
}

/// 通常攻撃を繰り返す決定的な絶対時刻schedule。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttackCadence {
    interval_milliseconds: u64,
    next_attack_at_milliseconds: Option<u64>,
}

impl AttackCadence {
    /// 停止状態のscheduleを作る。interval 0は時刻を進められないため受け付けない。
    pub const fn new(interval_milliseconds: u64) -> Option<Self> {
        if interval_milliseconds == 0 {
            return None;
        }
        Some(Self {
            interval_milliseconds,
            next_attack_at_milliseconds: None,
        })
    }

    pub const fn interval_milliseconds(self) -> u64 {
        self.interval_milliseconds
    }

    pub const fn next_attack_at_milliseconds(self) -> Option<u64> {
        self.next_attack_at_milliseconds
    }

    /// 最初の絶対攻撃時刻を設定する。その時刻になればすぐdueとなる。
    pub fn start_at(&mut self, first_attack_at_milliseconds: u64) {
        self.next_attack_at_milliseconds = Some(first_attack_at_milliseconds);
    }

    pub fn stop(&mut self) {
        self.next_attack_at_milliseconds = None;
    }

    /// `now`までにdueとなった攻撃を数え、遅れて呼ばれても元の周期phaseを保つ。停止中または
    /// 絶対時刻の進行が`u64`を越える場合は`None`。overflow時は次の時刻を変更しない。
    pub fn take_due_attacks(&mut self, now_milliseconds: u64) -> Option<u64> {
        let next = self.next_attack_at_milliseconds?;
        if now_milliseconds < next {
            return Some(0);
        }

        let due = (now_milliseconds - next)
            .checked_div(self.interval_milliseconds)?
            .checked_add(1)?;
        let advance = due.checked_mul(self.interval_milliseconds)?;
        let next_attack_at_milliseconds = next.checked_add(advance)?;
        self.next_attack_at_milliseconds = Some(next_attack_at_milliseconds);
        Some(due)
    }
}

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
