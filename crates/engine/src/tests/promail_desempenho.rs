//! Engine tests: Promail's performance profile, picked from what the computer has, the setting or
//! the organisation; Low keeps less in memory, Normal keeps everything as it was.

use mailcraft_model::load::{Knobs, Machine, Tier};

use crate::policy::Organisation;

use super::*;

fn pc(cpus: usize, gb: u64) -> Machine {
    Machine { cpus, memory_mb: Some(gb * 1024), free_mb: Some(gb * 512), software_graphics: false, basic_graphics: false }
}

#[test]
fn a_modest_computer_keeps_less_and_a_usual_one_as_before() {
    let mut s = sample_session("perf-normal");
    let before = s.cache_limit;
    s.set_machine(pc(4, 8), false);
    assert_eq!((s.performance_tier(), s.cache_limit), (Tier::Normal, before), "Normal: as it always was");
    assert_eq!(s.performance_knobs(), Knobs::of(Tier::Normal));
    let mut s = sample_session("perf-low");
    s.set_machine(pc(2, 4), false);
    assert_eq!(s.performance_tier(), Tier::Low);
    assert_eq!(s.cache_limit, Knobs::of(Tier::Low).cache_messages);
    assert!(s.performance_said().unwrap().contains("modo Leve (4 GB de memória, 2 núcleos; automático)"), "{:?}", s.performance_said());
    // Chosen by hand: Máximo on the same computer, then back to automatic.
    s.run("view.performance", &json!({"value": "high"})).unwrap();
    assert_eq!((s.performance_tier(), s.cache_limit), (Tier::High, Knobs::of(Tier::High).cache_messages));
    s.run("view.performance", &json!({"value": "auto"})).unwrap();
    assert_eq!(s.performance_tier(), Tier::Low);
    assert!(s.run("view.performance", &json!({"value": "turbo"})).is_err());
    // What a test set stays until the profile changes.
    let mut s = sample_session("perf-test-limit");
    s.set_cache_limit(10);
    s.set_machine(pc(8, 8), false);
    assert_eq!(s.cache_limit, 10);
}

#[test]
fn the_organisation_may_set_the_profile() {
    let mut s = sample_session("perf-org");
    s.set_machine(pc(16, 32), false);
    assert_eq!(s.performance_tier(), Tier::High);
    s.set_organisation(Organisation::from_sources(vec![("test".into(), json!({"performance": {"value": "low", "locked": true}}), true)]));
    assert_eq!(s.performance_tier(), Tier::Low);
    let refused = s.run("view.performance", &json!({"value": "high"})).unwrap_err().to_string();
    assert!(refused.contains("Set by your organisation"), "{refused}");
    assert!(s.org.notes.is_empty(), "{:?}", s.org.notes);
}
