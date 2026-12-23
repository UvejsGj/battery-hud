use battery_hud::glide::{Glide, Light, Thing, light};
use std::time::{Duration, Instant};

const TIME: Duration = Duration::from_millis(200);
const KNOB: Thing = Thing::Switch("A");

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Where the knob is at each of these times, in milliseconds, on its way to `to`.
fn way(glide: &mut Glide, start: Instant, times: &[u64], to: f32) -> Vec<f32> {
    let at = |time: &u64| {
        glide.set_time(start + ms(*time));
        glide.to(KNOB, 0.0, to, TIME)
    };
    times.iter().map(at).collect()
}

#[test]
fn goes_to_its_place_without_a_jump() {
    let start = Instant::now();
    let mut glide = Glide::new(true, start);

    let times: Vec<u64> = (0..=240).step_by(4).collect();
    let way = way(&mut glide, start, &times, 100.0);

    assert_eq!(way[0], 0.0);
    assert_eq!(way[50..], [100.0; 11], "it arrives after the time and stays");
    let steps: Vec<f32> = way.windows(2).map(|two| two[1] - two[0]).collect();
    assert!(steps.iter().all(|step| (0.0..10.0).contains(step)), "{steps:?}");
    assert!(steps[..49].windows(2).all(|two| two[1] <= two[0] + 0.001), "it only gets slower: {steps:?}");
}

#[test]
fn something_new_starts_where_it_is_told() {
    let start = Instant::now();
    let mut glide = Glide::new(true, start);

    assert_eq!(glide.to(KNOB, 5.0, 9.0, TIME), 5.0);
    assert!(glide.is_moving());
    assert_eq!(glide.to(Thing::Switch("B"), 9.0, 9.0, TIME), 9.0);
}

#[test]
fn turns_around_from_where_it_is() {
    let start = Instant::now();
    let mut glide = Glide::new(true, start);
    let before = way(&mut glide, start, &[0, 60], 100.0)[1];

    let back = way(&mut glide, start, &[60, 64, 260], 0.0);

    assert_eq!(back[0], before);
    assert!(back[1] < before && back[1] > before - 20.0, "{back:?} from {before}");
    assert_eq!(back[2], 0.0);
}

#[test]
fn says_whether_anything_still_moves() {
    let start = Instant::now();
    let mut glide = Glide::new(true, start);
    assert!(!glide.is_moving());

    way(&mut glide, start, &[0], 1.0);
    assert!(glide.is_moving());
    glide.set_time(start + ms(199));
    assert!(glide.is_moving());
    glide.set_time(start + ms(200));
    assert!(!glide.is_moving());

    way(&mut glide, start, &[300, 900], 1.0);
    assert!(!glide.is_moving(), "it is there already");
}

#[test]
fn can_happen_again() {
    let start = Instant::now();
    let mut glide = Glide::new(true, start);
    assert_eq!(glide.part(&Thing::Refresh), 1.0, "it never began");

    for start in [start + ms(1000), start + ms(1100)] {
        glide.again(Thing::Refresh, start, TIME);
        assert_eq!(glide.part(&Thing::Refresh), 0.0);
        glide.set_time(start + ms(50));
        assert!((0.1..0.9).contains(&glide.part(&Thing::Refresh)));
        assert!(glide.is_moving());
    }
    glide.set_time(start + ms(1300));
    assert_eq!(glide.part(&Thing::Refresh), 1.0);
}

/// For people who turned the animations of Windows off.
#[test]
fn everything_can_be_where_it_belongs_at_once() {
    let start = Instant::now();
    let mut glide = Glide::new(false, start);

    assert_eq!(way(&mut glide, start, &[0, 50], 100.0), [100.0; 2]);
    assert_eq!(way(&mut glide, start, &[60, 70], 0.0), [0.0; 2]);
    glide.again(Thing::Refresh, start + ms(100), TIME);
    assert_eq!(glide.part(&Thing::Refresh), 1.0);
    assert!(!glide.is_moving());
}

#[test]
fn a_light_comes_by_every_few_seconds() {
    // Not while the bars still fill.
    assert_eq!(light(ms(0)), Light::In(ms(800)));
    assert_eq!(light(ms(799)), Light::In(ms(1)));
    let passes = |start: u64| {
        let at = |time: u64| match light(ms(start + time)) {
            Light::At(part) => part,
            Light::In(wait) => panic!("nothing for {wait:?} at {time}"),
        };
        assert_eq!(at(0), 0.0);
        assert!((at(600) - 0.5).abs() < 0.01);
        assert!((0.95..1.0).contains(&at(1190)));
        assert_eq!(light(ms(start + 1200)), Light::In(ms(1200)));
        assert_eq!(light(ms(start + 2399)), Light::In(ms(1)));
    };
    passes(800);
    passes(800 + 2400);
    passes(800 + 1000 * 2400);
}

/// It takes a moment until a new window is there. Without this, the start of the movement would be over by then.
#[test]
fn everything_can_begin_a_little_later() {
    let start = Instant::now();
    let after = |ms| start + Duration::from_millis(ms);
    let mut glide = Glide::new(true, start);
    glide.again(Thing::Panel, start, Duration::from_millis(100));
    glide.to(Thing::Switch("a"), 0.0, 1.0, Duration::from_millis(100));

    glide.start_over(after(40));

    assert_eq!(glide.part(&Thing::Panel), 0.0);
    assert_eq!(glide.to(Thing::Switch("a"), 0.0, 1.0, Duration::from_millis(100)), 0.0);
    glide.set_time(after(139));
    assert!(glide.is_moving());
    glide.set_time(after(140));
    assert!(!glide.is_moving());
    assert_eq!(glide.part(&Thing::Panel), 1.0);
}
