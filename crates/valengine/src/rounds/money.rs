//! What a match in rounds pays, and what its bots buy with it.
use crate::bots::BotGun;
use crate::random::Random;
use crate::weapons::stats::{WeaponInfo, catalog, find_weapon};

/// Each half begins with this.
pub const STARTS: i32 = 800;
/// The last round of all: for everybody, so that it is about playing and not about money.
pub const LAST: i32 = 5000;
pub const MOST: i32 = 9000;
pub const WON: i32 = 3000;
/// For each player of the side that lost, and more for each loss in a row before it.
pub const LOST: i32 = 2200;
pub const LOST_AGAIN: i32 = 400;
pub const KILL: i32 = 200;
/// For each player of the side that planted.
pub const PLANTED: i32 = 300;

/// Points, and what they cost.
pub const LIGHT: (f32, i32) = (25.0, 400);
pub const FULL: (f32, i32) = (50.0, 1000);

/// For a loss after so many others in a row.
pub fn for_loss(before: i32) -> i32 {
    LOST + LOST_AGAIN * before.clamp(0, 2)
}

/// 0: what takes both hands. 1: a sidearm.
pub fn slot_of(w: &WeaponInfo) -> usize {
    usize::from(w.category == "Sidearms")
}

/// What everybody has without paying.
pub fn free_sidearm() -> &'static str {
    let free = catalog().iter().find(|w| w.price == 0);
    free.map_or(catalog()[0].name, |w| w.name)
}

pub fn free_gun() -> BotGun {
    gun(free_sidearm())
}

fn gun(name: &str) -> BotGun {
    let mut all = BotGun::all().iter().copied();
    all.find(|g| g.name() == name).unwrap_or_default()
}

pub fn price_of(name: &str) -> i32 {
    find_weapon(name).map_or(0, |w| w.price)
}

/// What the player has: the weapons by their places, and the shield.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kit {
    pub weapons: [String; 2],
    pub shield: f32,
}

impl Kit {
    pub fn bare() -> Self {
        Self {
            weapons: [String::new(), free_sidearm().into()],
            shield: 0.0,
        }
    }
}

/// The money of the player, and the way back from everything bought in the same break.
#[derive(Clone, Debug, Default)]
pub struct Purse {
    pub money: i32,
    pub kit: Kit,
    /// What the player came into this break with, and what was paid since for each place and for the shield.
    before: Kit,
    paid: [i32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    Bought,
    /// What was bought in this break goes back, for the same money.
    Returned,
    /// So much is missing.
    Missing(i32),
    /// The player has it already.
    Has,
}

impl Purse {
    pub fn with(money: i32) -> Self {
        Self {
            money,
            kit: Kit::bare(),
            ..Default::default()
        }
    }

    /// Another break begins.
    pub fn open(&mut self) {
        self.before = self.kit.clone();
        self.paid = [0; 3];
    }

    pub fn earn(&mut self, much: i32) {
        self.money = (self.money + much).min(MOST);
    }

    /// What it would be: nothing changes.
    pub fn deal(&self, name: &str) -> Deal {
        let Some(w) = find_weapon(name) else {
            return Deal::Has;
        };
        let k = slot_of(w);
        self.judge(self.kit.weapons[k] == name, w.price, k)
    }

    pub fn shield_deal(&self, (points, price): (f32, i32)) -> Deal {
        self.judge(self.kit.shield >= points, price, 2)
    }

    fn judge(&self, has: bool, price: i32, place: usize) -> Deal {
        let have = self.money + self.paid[place];
        if has && self.paid[place] > 0 {
            Deal::Returned
        } else if has {
            Deal::Has
        } else if have < price {
            Deal::Missing(price - have)
        } else {
            Deal::Bought
        }
    }

    pub fn buy(&mut self, name: &str) -> Deal {
        let deal = self.deal(name);
        let Some(w) = find_weapon(name) else {
            return deal;
        };
        let k = slot_of(w);
        match deal {
            Deal::Bought => {
                self.pay(w.price, k);
                self.kit.weapons[k] = name.into();
            }
            Deal::Returned => {
                self.pay(0, k);
                self.kit.weapons[k] = self.before.weapons[k].clone();
            }
            _ => {}
        }
        deal
    }

    pub fn buy_shield(&mut self, which: (f32, i32)) -> Deal {
        let mut deal = self.shield_deal(which);
        // the smaller one after the bigger one takes its place
        if deal == Deal::Returned && self.kit.shield > which.0 {
            deal = Deal::Bought;
        }
        match deal {
            Deal::Bought => {
                self.pay(which.1, 2);
                self.kit.shield = which.0;
            }
            Deal::Returned => {
                self.pay(0, 2);
                self.kit.shield = self.before.shield;
            }
            _ => {}
        }
        deal
    }

    fn pay(&mut self, price: i32, place: usize) {
        self.money += std::mem::replace(&mut self.paid[place], price) - price;
    }
}

fn pay(money: &mut i32, price: i32) -> bool {
    let can = *money >= price;
    if can {
        *money -= price;
    }
    can
}

/// The best shield there is money for.
fn cover(money: &mut i32, shield: f32) -> f32 {
    for (points, price) in [FULL, LIGHT] {
        if shield < points && pay(money, price) {
            return points;
        }
    }
    shield
}

/// A bot's shopping: what it holds after it, and its shield. `all_in`: no round comes after this one that would be worth saving for.
pub fn shop(
    money: &mut i32,
    has: BotGun,
    shield: f32,
    all_in: bool,
    rng: &mut Random,
) -> (BotGun, f32) {
    const SAVES_FOR: i32 = 3900; // a rifle and the full shield
    let (mut gun, mut armor) = (has, shield);
    let worth = price_of(has.name());
    let rich = *money >= SAVES_FOR;
    let begins = *money <= STARTS && worth == 0;
    // after a loss there are at least so much more
    let waits =
        !rich && !all_in && !begins && *money + LOST + LOST_AGAIN >= SAVES_FOR && *money < 2600;
    if begins {
        if rng.pick(100) < 55 {
            if armor < LIGHT.0 && pay(money, LIGHT.1) {
                armor = LIGHT.0;
            }
        } else if let Some(g) = dearest("Sidearms", *money, rng) {
            pay(money, price_of(g.name()));
            gun = g;
        }
        return (gun, armor);
    }
    if waits && worth == 0 {
        return (gun, armor);
    }
    if worth >= 2000 {
        return (gun, cover(money, armor));
    }
    let kinds: &[(&str, usize)] = if rich {
        &[("Rifles", 78), ("Sniper Rifles", 13), ("Machine Guns", 9)]
    } else {
        &[("SMGs", 45), ("Rifles", 25), ("Shotguns", 30)]
    };
    let mut luck = rng.pick(100);
    let kind = kinds.iter().find(|k| {
        let is = luck < k.1;
        luck = luck.saturating_sub(k.1);
        is
    });
    let leaves = if rich { LIGHT.1 } else { 0 };
    let most = *money - leaves;
    let found = kind.and_then(|k| dearest(k.0, most, rng));
    let enough = |g: &BotGun| !rich || price_of(g.name()) >= 2000;
    let other = if rich { "Rifles" } else { "SMGs" };
    if let Some(g) = found.filter(enough).or_else(|| dearest(other, most, rng)) {
        let price = price_of(g.name());
        if price > worth && pay(money, price) {
            gun = g;
        }
    }
    (gun, cover(money, armor))
}

/// One of the two dearest of a kind that so much money can buy.
fn dearest(category: &str, most: i32, rng: &mut Random) -> Option<BotGun> {
    let mut all: Vec<&WeaponInfo> = catalog()
        .iter()
        .filter(|w| w.category == category && w.price <= most && w.price > 0)
        .collect();
    all.sort_by_key(|w| -w.price);
    let second = all.len() > 1 && rng.pick(100) < 30;
    all.get(usize::from(second)).map(|w| gun(w.name))
}
