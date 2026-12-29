use crate::choices::Choices;
use crate::engine::generate_instructions::get_effective_speed;
use crate::state::{SideReference, State};
use std::cell::RefCell;

#[derive(Debug, Clone)]
pub struct Hit {
    pub move_id: Choices,
    pub damage: i16,
    pub crit: bool,
    pub roll: i16,
}

#[derive(Debug, Default, Clone)]
pub struct SideOracle {
    pub hits: Vec<Hit>,
    pub confusion: Option<i16>,
    pub future_sight: Option<i16>,
}

#[derive(Debug, Clone)]
pub struct CalculatedDamage {
    pub side_ref: SideReference,
    pub move_id: Choices,
    pub max: i16,
    pub max_crit: i16,
    pub effectiveness: f32,
}

thread_local! {
    static ORACLE: RefCell<[SideOracle; 2]> = RefCell::new(Default::default());
    static CALCULATED: RefCell<Vec<CalculatedDamage>> = const { RefCell::new(Vec::new()) };
}

pub fn set_oracle(side_one: SideOracle, side_two: SideOracle) {
    ORACLE.with(|o| *o.borrow_mut() = [side_one, side_two]);
    CALCULATED.with(|c| c.borrow_mut().clear());
}

pub fn take_calculated() -> Vec<CalculatedDamage> {
    CALCULATED.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

pub fn effective_speed(state: &State, side_ref: SideReference) -> i16 {
    get_effective_speed(state, &side_ref)
}

fn with_side<T>(side_ref: SideReference, f: impl Fn(&SideOracle) -> T) -> T {
    ORACLE.with(|o| {
        f(&o.borrow()[match side_ref {
            SideReference::SideOne => 0,
            SideReference::SideTwo => 1,
        }])
    })
}

pub fn hit_count(
    side_ref: SideReference,
    move_id: Choices,
    calculated: (i16, i16),
    effectiveness: f32,
) -> Option<i8> {
    CALCULATED.with(|c| {
        c.borrow_mut().push(CalculatedDamage {
            side_ref,
            move_id,
            max: calculated.0,
            max_crit: calculated.1,
            effectiveness,
        })
    });
    match with_side(side_ref, |s| {
        s.hits.iter().filter(|h| h.move_id == move_id).count()
    }) {
        0 => None,
        n => Some(n as i8),
    }
}

pub fn hit_damage(side_ref: SideReference, move_id: Choices, hit: i8, default: i16) -> i16 {
    with_side(side_ref, |s| {
        s.hits
            .iter()
            .filter(|h| h.move_id == move_id)
            .nth(hit as usize)
            .map(|h| h.damage)
    })
    .unwrap_or(default)
}

pub fn confusion_damage(side_ref: SideReference, default: i16) -> i16 {
    with_side(side_ref, |s| s.confusion).unwrap_or(default)
}

pub fn future_sight_damage(side_ref: SideReference, default: i16) -> i16 {
    with_side(side_ref, |s| s.future_sight).unwrap_or(default)
}
