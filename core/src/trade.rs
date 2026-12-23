//! Villager trading. Azalea can open the trading screen but ignores the offers
//! the server sends with it, so this fills that gap.

use std::time::Duration;

use azalea::{
    Client,
    container::handle::{ContainerHandle, ContainerHandleRef},
    protocol::packets::game::{
        ClientboundMerchantOffers, ServerboundSelectTrade, c_merchant_offers::MerchantOffer,
    },
    registry::{builtin::ItemKind, item::ItemStack},
};
use tokio::time::{Instant, sleep, timeout};

use crate::bot::Session;

const RESULT_SLOT: usize = 2;
const TICK: Duration = Duration::from_millis(50);
/// Long enough for the server to answer even with a poor connection.
const REPLY_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amount {
    pub item: ItemKind,
    pub count: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub cost: Amount,
    pub cost_b: Option<Amount>,
    pub result: Amount,
    pub uses: i32,
    pub max_uses: i32,
    pub sold_out: bool,
}

impl Offer {
    fn from_packet(offer: &MerchantOffer) -> Self {
        let base = offer.base_cost_a.count;
        let max_stack = ItemStack::new(offer.base_cost_a.item, 1).max_stack();
        Self {
            cost: Amount {
                item: offer.base_cost_a.item,
                count: price(
                    base,
                    offer.demand,
                    offer.price_multiplier,
                    offer.special_price_diff,
                    max_stack,
                ),
            },
            cost_b: offer.cost_b.as_ref().map(|c| Amount {
                item: c.item,
                count: c.count,
            }),
            result: Amount {
                item: offer.result.kind(),
                count: offer.result.count(),
            },
            uses: offer.uses,
            max_uses: offer.max_uses,
            sold_out: offer.out_of_stock || offer.uses >= offer.max_uses,
        }
    }
}

/// The price after demand and reputation, as the vanilla game works it out.
fn price(base: i32, demand: i32, multiplier: f32, special: i32, max_stack: i32) -> i32 {
    let from_demand = ((base as f32 * demand as f32 * multiplier).floor() as i32).max(0);
    (base + from_demand + special).clamp(1, max_stack.max(1))
}

pub(crate) trait MaxStack {
    fn max_stack(&self) -> i32;
}
impl MaxStack for ItemStack {
    fn max_stack(&self) -> i32 {
        use azalea::registry::item::{ItemComponentsExt, components::MaxStackSize};
        self.get_component::<MaxStackSize>()
            .map_or(64, |size| size.count)
    }
}

/// An open trading screen. It closes when dropped, and the server then hands
/// back any payment left in it.
pub struct Trading {
    translated: bool,
    client: Client,
    screen: ContainerHandle,
    pub offers: Vec<Offer>,
}

impl Trading {
    /// Opens the trading screen of a villager that is already within reach.
    pub async fn open(
        session: &Session,
        villager: azalea::ecs::entity::Entity,
    ) -> Result<Self, String> {
        let client = session.client.clone();
        let mut offers = session.offers.clone();
        // Forget the offers of any earlier villager.
        offers.borrow_and_update();
        client.entity_interact(villager);
        let screen = client
            .wait_for_container_open(Some(60))
            .await
            .map_err(|_| "the villager didn't open its trades (is it asleep, or without a job?)")?;
        let id = screen.id();
        let packet = timeout(
            REPLY_TIMEOUT,
            offers.wait_for(|o| o.as_ref().is_some_and(|o| o.container_id == id)),
        )
        .await
        .map_err(|_| "the villager didn't send its trades")?
        .map_err(|_| "the bot disconnected")?
        .clone();
        let packet: &ClientboundMerchantOffers = packet.as_deref().expect("checked above");
        let offers = packet.offers.iter().map(Offer::from_packet).collect();
        Ok(Self {
            translated: session.translated,
            client,
            screen,
            offers,
        })
    }

    /// Makes up to `max` trades one at a time and returns how many went
    /// through. Stops early when the bot can't pay, has no room, or the offer
    /// sells out.
    pub async fn trade(&mut self, index: usize, max: u32) -> Result<u32, String> {
        let mut done = 0;
        while done < max {
            let offer = self.offers[index].clone();
            if offer.sold_out || !self.can_pay(&offer)? {
                break;
            }
            self.client
                .write_packet(ServerboundSelectTrade { item: index as u32 });
            // The server refills the payment slots and then shows the result.
            // Give it time first, so we don't act on the previous result.
            sleep(TICK * 4).await;
            if !self.wait_for_result(offer.result).await? {
                break;
            }
            let Some(room) = self.room_for_result()? else {
                break;
            };
            let before = self.count(offer.result.item)?;
            self.screen.left_click(RESULT_SLOT);
            // Old servers ignore a click until the one before it is settled.
            sleep(TICK * if self.translated { 4 } else { 1 }).await;
            self.screen.left_click(room);
            // Our own guess shows up at once, so wait for the server's version
            // before believing it.
            sleep(TICK * 6).await;
            if self.count(offer.result.item)? < before + offer.result.count {
                break;
            }
            done += 1;
            let offer = &mut self.offers[index];
            offer.uses += 1;
            offer.sold_out = offer.uses >= offer.max_uses;
        }
        Ok(done)
    }

    async fn wait_for_result(&self, result: Amount) -> Result<bool, String> {
        let deadline = Instant::now() + REPLY_TIMEOUT;
        loop {
            let item = self.slot(RESULT_SLOT)?;
            if item.kind() == result.item && item.count() == result.count {
                return Ok(true);
            }
            if Instant::now() > deadline {
                return Ok(false);
            }
            sleep(TICK).await;
        }
    }

    fn can_pay(&self, offer: &Offer) -> Result<bool, String> {
        // Payment from the previous trade may still be on the counter.
        let on_counter = |item| -> Result<i32, String> {
            let mut total = 0;
            for slot in 0..RESULT_SLOT {
                let stack = self.slot(slot)?;
                if stack.kind() == item {
                    total += stack.count();
                }
            }
            Ok(total)
        };
        let mut needed = vec![offer.cost];
        if let Some(b) = offer.cost_b {
            match needed.iter_mut().find(|a| a.item == b.item) {
                Some(a) => a.count += b.count,
                None => needed.push(b),
            }
        }
        for amount in needed {
            if self.count(amount.item)? + on_counter(amount.item)? < amount.count {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// A slot of ours that the whole result fits into.
    fn room_for_result(&self) -> Result<Option<usize>, String> {
        let result = self.slot(RESULT_SLOT)?;
        let max = result.max_stack();
        let mut empty = None;
        for slot in self.screen.player_slots().map_err(closed)? {
            let item = slot.item().map_err(closed)?;
            let index = slot.index() as usize;
            if item.is_empty() {
                empty.get_or_insert(index);
            } else if item.is_compatible(&result) && item.count() + result.count() <= max {
                return Ok(Some(index));
            }
        }
        Ok(empty)
    }

    fn slot(&self, index: usize) -> Result<ItemStack, String> {
        self.screen.slot_ref_for(index).item().map_err(closed)
    }

    fn count(&self, item: ItemKind) -> Result<i32, String> {
        count_items(&self.screen, item)
    }
}

/// How many of an item are in the player's part of an open screen.
pub fn count_items(screen: &ContainerHandleRef, item: ItemKind) -> Result<i32, String> {
    let mut total = 0;
    for slot in screen.player_slots().map_err(closed)? {
        let stack = slot.item().map_err(closed)?;
        if stack.kind() == item {
            total += stack.count();
        }
    }
    Ok(total)
}

fn closed(e: impl std::fmt::Display) -> String {
    format!("the screen closed unexpectedly ({e})")
}

/// Finds the first offer that gives `buy` and takes `sell`, skipping sold-out
/// ones unless that is all there is.
pub fn find_offer(
    offers: &[Offer],
    buy: Option<ItemKind>,
    sell: Option<ItemKind>,
) -> Option<usize> {
    let matches = |o: &Offer| {
        buy.is_none_or(|item| o.result.item == item)
            && sell
                .is_none_or(|item| o.cost.item == item || o.cost_b.is_some_and(|b| b.item == item))
    };
    offers
        .iter()
        .position(|o| matches(o) && !o.sold_out)
        .or_else(|| offers.iter().position(matches))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(cost: ItemKind, result: ItemKind, sold_out: bool) -> Offer {
        Offer {
            cost: Amount {
                item: cost,
                count: 1,
            },
            cost_b: None,
            result: Amount {
                item: result,
                count: 1,
            },
            uses: 0,
            max_uses: 12,
            sold_out,
        }
    }

    #[test]
    fn prices_follow_demand_and_reputation() {
        assert_eq!(price(20, 0, 0.05, 0, 64), 20);
        assert_eq!(price(20, 4, 0.05, 0, 64), 24);
        // Low demand never makes it cheaper; reputation does.
        assert_eq!(price(20, -4, 0.05, 0, 64), 20);
        assert_eq!(price(20, 0, 0.05, -5, 64), 15);
        assert_eq!(price(2, 0, 0.05, -10, 64), 1);
        assert_eq!(price(60, 10, 0.2, 0, 64), 64);
        assert_eq!(price(10, 10, 0.2, 0, 16), 16);
    }

    #[test]
    fn offers_are_matched_by_what_the_bot_gets_and_gives() {
        let offers = [
            offer(ItemKind::Paper, ItemKind::Emerald, false),
            offer(ItemKind::Emerald, ItemKind::Bookshelf, true),
            offer(ItemKind::Emerald, ItemKind::Bookshelf, false),
        ];
        assert_eq!(
            find_offer(&offers, Some(ItemKind::Bookshelf), None),
            Some(2)
        );
        assert_eq!(find_offer(&offers, None, Some(ItemKind::Paper)), Some(0));
        assert_eq!(
            find_offer(&offers[..2], Some(ItemKind::Bookshelf), None),
            Some(1)
        );
        assert_eq!(find_offer(&offers, Some(ItemKind::Diamond), None), None);
    }
}
