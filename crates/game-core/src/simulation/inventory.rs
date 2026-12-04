use crate::content::{EquipmentSlot, ItemKind};
use crate::progression::{BaseStats, InventoryError};
use crate::{
    CharacterProgression, CombatRejectionReason, ContentPack, EntityId, ItemEffect,
    ObservationTier, PerceptionAxis, PerceptionSettings, ProgressionRole, Simulation,
};

const ITEM_GLOBAL_COOLDOWN_TICKS: u64 = 20;

impl Simulation {
    pub fn shop_available(
        &self,
        content: &ContentPack,
        actor: EntityId,
        shop_id: &str,
    ) -> Result<(), InventoryError> {
        self.validate_player_inventory_actor(actor)?;
        let shop = content.shop(shop_id).ok_or(InventoryError::UnknownShop)?;
        if self
            .world
            .entity(actor)
            .expect("player actor was validated")
            .position()
            .distance_to(shop.position())
            > f64::from(shop.radius_m())
        {
            return Err(InventoryError::OutsideShopRange);
        }
        Ok(())
    }

    pub fn buy_item(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        shop_id: &str,
        item_id: &str,
        quantity: u32,
    ) -> Result<Vec<u64>, InventoryError> {
        if quantity == 0 {
            return Err(InventoryError::InvalidQuantity);
        }
        self.shop_available(content, actor, shop_id)?;
        let shop = content.shop(shop_id).ok_or(InventoryError::UnknownShop)?;
        let listing = shop
            .listing(item_id)
            .ok_or(InventoryError::ItemNotBuyable)?;
        let price = listing.buy_price().ok_or(InventoryError::ItemNotBuyable)?;
        let item = content.item(item_id).ok_or(InventoryError::UnknownItem)?;
        let rules = content
            .progression()
            .ok_or(InventoryError::NoProgressionRecord)?;
        let cost = price
            .checked_mul(u64::from(quantity))
            .ok_or(InventoryError::CapacityExceeded)?;
        let current = self
            .progression
            .get(&actor)
            .ok_or(InventoryError::NoProgressionRecord)?;

        match item.kind() {
            ItemKind::Material | ItemKind::Consumable { .. } => {
                let stack_cap = item.stack_cap().ok_or(InventoryError::CapacityExceeded)?;
                let mut updated = current.clone();
                updated.buy_stack(item_id, quantity, price, stack_cap)?;
                self.progression.insert(actor, updated);
                Ok(Vec::new())
            }
            ItemKind::Equipment { .. } => {
                let owned_count =
                    u32::try_from(current.equipment_instances().count()).unwrap_or(u32::MAX);
                if owned_count
                    .checked_add(quantity)
                    .is_none_or(|count| count > rules.inventory_stack_cap())
                {
                    return Err(InventoryError::CapacityExceeded);
                }
                let mut updated = current.clone();
                updated.spend_wallet(cost)?;
                let mut next_instance = self.next_item_instance_id;
                let mut new_ids = Vec::with_capacity(quantity as usize);
                for _ in 0..quantity {
                    let instance_id = next_instance.ok_or(InventoryError::InstanceIdExhausted)?;
                    new_ids.push(instance_id);
                    next_instance = instance_id.checked_add(1);
                }
                for instance_id in &new_ids {
                    updated.add_equipment_instance(*instance_id, item_id.to_owned());
                }
                self.next_item_instance_id = next_instance;
                self.progression.insert(actor, updated);
                Ok(new_ids)
            }
        }
    }

    pub fn sell_stack_item(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        shop_id: &str,
        item_id: &str,
        quantity: u32,
    ) -> Result<(), InventoryError> {
        if quantity == 0 {
            return Err(InventoryError::InvalidQuantity);
        }
        self.shop_available(content, actor, shop_id)?;
        let shop = content.shop(shop_id).ok_or(InventoryError::UnknownShop)?;
        let listing = shop
            .listing(item_id)
            .ok_or(InventoryError::ItemNotSellable)?;
        let price = listing
            .sell_price()
            .ok_or(InventoryError::ItemNotSellable)?;
        let item = content.item(item_id).ok_or(InventoryError::UnknownItem)?;
        if !matches!(
            item.kind(),
            ItemKind::Material | ItemKind::Consumable { .. }
        ) {
            return Err(InventoryError::ItemIsNotEquipment);
        }
        let wallet_cap = content
            .progression()
            .ok_or(InventoryError::NoProgressionRecord)?
            .wallet_cap();
        let current = self
            .progression
            .get(&actor)
            .ok_or(InventoryError::NoProgressionRecord)?;
        let mut updated = current.clone();
        updated.sell_stack(item_id, quantity, price, wallet_cap)?;
        self.progression.insert(actor, updated);
        Ok(())
    }

    pub fn sell_equipment_instance(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        shop_id: &str,
        item_id: &str,
        instance_id: u64,
    ) -> Result<(), InventoryError> {
        self.shop_available(content, actor, shop_id)?;
        let shop = content.shop(shop_id).ok_or(InventoryError::UnknownShop)?;
        let price = shop
            .listing(item_id)
            .and_then(|listing| listing.sell_price())
            .ok_or(InventoryError::ItemNotSellable)?;
        if !matches!(
            content
                .item(item_id)
                .ok_or(InventoryError::UnknownItem)?
                .kind(),
            ItemKind::Equipment { .. }
        ) {
            return Err(InventoryError::ItemIsNotEquipment);
        }
        let wallet_cap = content
            .progression()
            .ok_or(InventoryError::NoProgressionRecord)?
            .wallet_cap();
        let current = self
            .progression
            .get(&actor)
            .ok_or(InventoryError::NoProgressionRecord)?;
        let instance = current
            .equipment_instance(instance_id)
            .ok_or(InventoryError::InstanceNotOwned)?;
        if instance.item_id() != item_id {
            return Err(InventoryError::InstanceNotOwned);
        }
        if current.is_equipped(instance_id) {
            return Err(InventoryError::ItemEquipped);
        }
        let mut updated = current.clone();
        updated.credit_wallet(price, wallet_cap)?;
        updated.remove_equipment_instance(instance_id);
        self.progression.insert(actor, updated);
        Ok(())
    }

    pub fn equip_item(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        instance_id: u64,
    ) -> Result<(), InventoryError> {
        self.validate_player_inventory_actor(actor)?;
        let character = self
            .progression
            .get(&actor)
            .ok_or(InventoryError::NoProgressionRecord)?;
        let instance = character
            .equipment_instance(instance_id)
            .ok_or(InventoryError::InstanceNotOwned)?;
        if character.is_equipped(instance_id) {
            return Err(InventoryError::ItemEquipped);
        }
        let item = content
            .item(instance.item_id())
            .ok_or(InventoryError::UnknownItem)?;
        let ItemKind::Equipment { slot, .. } = item.kind() else {
            return Err(InventoryError::ItemIsNotEquipment);
        };
        let slot = *slot;
        let mut updated = character.clone();
        updated.set_equipped_item(slot, instance_id);
        self.progression.insert(actor, updated);
        self.refresh_equipment_derived_state(content, actor);
        Ok(())
    }

    pub fn unequip_item(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        slot: EquipmentSlot,
    ) -> Result<u64, InventoryError> {
        self.validate_player_inventory_actor(actor)?;
        let character = self
            .progression
            .get(&actor)
            .ok_or(InventoryError::NoProgressionRecord)?;
        let mut updated = character.clone();
        let instance_id = updated
            .clear_equipped_slot(slot)
            .ok_or(InventoryError::InstanceNotOwned)?;
        self.progression.insert(actor, updated);
        self.refresh_equipment_derived_state(content, actor);
        Ok(instance_id)
    }

    fn validate_player_inventory_actor(&self, actor: EntityId) -> Result<(), InventoryError> {
        let entity = self
            .world
            .entity(actor)
            .ok_or(InventoryError::UnknownActor)?;
        if !entity.is_alive() {
            return Err(InventoryError::ActorDead);
        }
        if self.combat_session.rosters().is_some() {
            return Err(InventoryError::ShopUnavailable);
        }
        let character = self
            .progression
            .get(&actor)
            .ok_or(InventoryError::NoProgressionRecord)?;
        if character.role() != ProgressionRole::Player {
            return Err(InventoryError::NotPlayerCharacter);
        }
        Ok(())
    }

    fn refresh_equipment_derived_state(&mut self, content: &ContentPack, actor: EntityId) {
        let Some(character) = self.progression.get(&actor) else {
            return;
        };
        let mut values = [0_u32; 7];
        for (_, instance_id) in character.equipped_items() {
            let Some(instance) = character.equipment_instance(instance_id) else {
                continue;
            };
            let Some(item) = content.item(instance.item_id()) else {
                continue;
            };
            if let ItemKind::Equipment { stat_bonuses, .. } = item.kind() {
                for (index, stat) in [
                    crate::BaseStat::Strength,
                    crate::BaseStat::Vitality,
                    crate::BaseStat::Agility,
                    crate::BaseStat::Intelligence,
                    crate::BaseStat::Mind,
                    crate::BaseStat::Dexterity,
                    crate::BaseStat::Luck,
                ]
                .into_iter()
                .enumerate()
                {
                    values[index] = values[index].saturating_add(u32::from(stat_bonuses.get(stat)));
                }
            }
        }
        let bonuses = BaseStats::new(
            values[0].min(u32::from(u16::MAX)) as u16,
            values[1].min(u32::from(u16::MAX)) as u16,
            values[2].min(u32::from(u16::MAX)) as u16,
            values[3].min(u32::from(u16::MAX)) as u16,
            values[4].min(u32::from(u16::MAX)) as u16,
            values[5].min(u32::from(u16::MAX)) as u16,
            values[6].min(u32::from(u16::MAX)) as u16,
        );
        let Some(character) = self.progression.get_mut(&actor) else {
            return;
        };
        character.set_equipment_stat_bonuses(bonuses);
        if let Some(rules) = content.progression() {
            self.world.set_maximum_resources(
                actor,
                character.maximum_hp(rules),
                character.maximum_mp(rules),
            );
        }
        self.refresh_learned_perception(content, actor);
    }

    pub(super) fn apply_use_item_request(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        item_id: &str,
        events: &mut Vec<crate::SimulationEvent>,
        internal_effects: &mut Vec<crate::InternalEffectEvent>,
    ) -> Result<u32, CombatRejectionReason> {
        use super::combat::EffectAttribution;

        let entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if !entity.is_alive() {
            return Err(CombatRejectionReason::ActorDead);
        }
        let character = self
            .progression_character(actor)
            .ok_or(CombatRejectionReason::ItemNotOwned)?;
        if character.role() != ProgressionRole::Player {
            return Err(CombatRejectionReason::ItemNotOwned);
        }
        let item = content
            .item(item_id)
            .ok_or(CombatRejectionReason::UnknownItem)?;
        let ItemKind::Consumable {
            effect,
            cooldown_ticks,
        } = item.kind()
        else {
            return Err(CombatRejectionReason::NotConsumable);
        };
        if character.inventory().get(item_id).copied().unwrap_or(0) == 0 {
            return Err(CombatRejectionReason::ItemNotOwned);
        }
        let state = self
            .combatants
            .get(&actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if state.cast.is_some() {
            return Err(CombatRejectionReason::AlreadyCasting);
        }
        if self.tick < state.gcd_until_tick {
            return Err(CombatRejectionReason::GlobalCooldown);
        }
        if self.tick < state.recovery_until_tick {
            return Err(CombatRejectionReason::Recovery);
        }
        let cooldown_key = format!("item:{item_id}");
        if state
            .cooldowns
            .get(&cooldown_key)
            .is_some_and(|until| self.tick < *until)
        {
            return Err(CombatRejectionReason::Cooldown);
        }
        let amount = match effect {
            ItemEffect::RestoreHp { amount } => {
                let current = entity.current_hp();
                let maximum = entity.maximum_hp();
                let scaled = self.scale_progression_effect(actor, *amount, content, true);
                let reduction = self
                    .statuses
                    .healing_reduction_basis_points(actor, content)
                    .min(10_000);
                let modified = ((u128::from(scaled)
                    .saturating_mul(10_000_u128.saturating_sub(reduction)))
                    / 10_000)
                    .min(u128::from(u32::MAX)) as u32;
                modified.min(maximum.saturating_sub(current))
            }
            ItemEffect::RestoreMp { amount } => (*amount).min(
                entity
                    .mana()
                    .maximum_mp()
                    .saturating_sub(entity.mana().current_mp()),
            ),
        };
        if amount == 0 {
            return Err(CombatRejectionReason::NoConsumableEffect);
        }
        match effect {
            ItemEffect::RestoreHp { amount } => {
                self.apply_heal_effect(
                    EffectAttribution {
                        source: actor,
                        skill_id: None,
                        status_id: None,
                    },
                    actor,
                    *amount,
                    content,
                    events,
                    internal_effects,
                );
            }
            ItemEffect::RestoreMp { amount } => {
                let effective = self
                    .world
                    .mana_mut(actor)
                    .expect("live actor has mana")
                    .restore(*amount);
                internal_effects.push(crate::InternalEffectEvent::ManaRestored {
                    source: actor,
                    target: actor,
                    skill_id: None,
                    requested: *amount,
                    effective,
                });
            }
        }
        let Some(character) = self.progression.get_mut(&actor) else {
            return Err(CombatRejectionReason::ItemNotOwned);
        };
        let consumed = character.consume_inventory_item(item_id);
        debug_assert!(
            consumed,
            "item ownership was validated before effect application"
        );
        let state = self
            .combatants
            .get_mut(&actor)
            .expect("live actor has combat state");
        state.gcd_until_tick = self.tick.saturating_add(ITEM_GLOBAL_COOLDOWN_TICKS);
        state.cooldowns.insert(
            cooldown_key,
            self.tick.saturating_add(u64::from(*cooldown_ticks)),
        );
        Ok(amount)
    }
}

impl Simulation {
    pub fn equipment_slot_name(slot: EquipmentSlot) -> &'static str {
        match slot {
            EquipmentSlot::Weapon => "weapon",
            EquipmentSlot::Armor => "armor",
            EquipmentSlot::Accessory => "accessory",
        }
    }

    pub fn equipped_item_id(character: &CharacterProgression, slot: EquipmentSlot) -> Option<&str> {
        character
            .equipped_instance_id(slot)
            .and_then(|instance_id| character.equipment_instance(instance_id))
            .map(|instance| instance.item_id())
    }
}

pub(super) fn merge_perception_bonus(
    settings: PerceptionSettings,
    axis: PerceptionAxis,
    tier: ObservationTier,
) -> PerceptionSettings {
    if tier > settings.tier(axis) {
        settings.with_tier(axis, tier)
    } else {
        settings
    }
}
