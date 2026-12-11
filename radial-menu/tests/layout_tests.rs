use rusty_radial_menu::layout::*;

#[test]
fn up_to_six_slots_use_one_ring() {
    for n in 1..=6 {
        let l = compute_layout(n);
        assert_eq!(l.rings.len(), 1, "{n}");
        assert_eq!(l.slots.len(), n);
    }
}

#[test]
fn slots_past_the_sixth_go_to_an_outer_ring() {
    for n in 7..=MAX_SLOTS {
        let l = compute_layout(n);
        assert_eq!(l.rings.len(), 2, "{n}");
        assert_eq!(l.rings[0].count, 6);
        assert_eq!(l.rings[1].count, n - 6);
        assert_eq!(l.slots.len(), n);
    }
}

#[test]
fn the_inner_ring_stays_in_place_when_the_outer_ring_appears() {
    let six = compute_layout(6);
    for n in 7..=MAX_SLOTS {
        let l = compute_layout(n);
        for i in 0..6 {
            assert_eq!((l.slots[i].x, l.slots[i].y), (six.slots[i].x, six.slots[i].y));
        }
    }
}

#[test]
fn every_system_preset_fits() {
    assert!(rusty_radial_menu::presets::system_presets().len() <= MAX_SLOTS);
}

#[test]
fn icons_keep_the_ring_gap_from_each_other() {
    for n in 2..=MAX_SLOTS {
        let l = compute_layout(n);
        for i in 0..n {
            for j in 0..i {
                let d = (l.slots[i].x - l.slots[j].x).hypot(l.slots[i].y - l.slots[j].y);
                assert!(d >= ITEM_SIZE + RING_GAP - 1e-9, "n={n} {i} {j}");
            }
        }
    }
}

#[test]
fn first_slot_is_at_the_top() {
    let l = compute_layout(5);
    assert!((l.slots[0].angle + 90.0).abs() < 1e-9);
    assert!(l.slots[0].x.abs() < 1e-9);
    assert!(l.slots[0].y < 0.0);
}

#[test]
fn hit_test_finds_each_slot_at_its_own_position() {
    for n in 1..=MAX_SLOTS {
        let l = compute_layout(n);
        for i in 0..n {
            assert_eq!(
                hit_test(&l, l.slots[i].x, l.slots[i].y),
                Hit::Slot(i),
                "n={n} i={i}"
            );
        }
    }
}

#[test]
fn hit_test_center_and_outside() {
    let l = compute_layout(6);
    assert_eq!(hit_test(&l, 0.0, 0.0), Hit::Hub);
    assert_eq!(hit_test(&l, 10.0, -10.0), Hit::Hub);
    assert_eq!(hit_test(&l, 0.0, -(l.outer + 1.0)), Hit::None);
}

#[test]
fn hit_test_picks_by_direction_inside_the_ring() {
    let l = compute_layout(4);
    assert_eq!(hit_test(&l, 0.0, -(l.outer - 1.0)), Hit::Slot(0));
    assert_eq!(hit_test(&l, l.outer - 1.0, 3.0), Hit::Slot(1));
}

#[test]
fn hit_test_ignores_points_just_past_the_ring() {
    let l = compute_layout(4);
    assert_eq!(hit_test(&l, 0.0, -(l.outer + 40.0)), Hit::None);
    assert_eq!(hit_test(&l, l.outer + 40.0, 3.0), Hit::None);
}

#[test]
fn clamp_keeps_the_plate_on_screen() {
    let l = compute_layout(6);
    let mon = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    let c = clamp_center(&l, Point::new(5.0, 5.0), mon);
    assert!(c.x - l.plate >= 0.0);
    assert!(c.y - l.plate >= 0.0);
    let d = clamp_center(&l, Point::new(1919.0, 1079.0), mon);
    assert!(d.x + l.plate <= 1920.0);
    assert!(d.y + l.plate + 40.0 <= 1080.0);
}

#[test]
fn unwrap_takes_the_short_way() {
    assert_eq!(unwrap_angle(170.0, -170.0), 190.0);
    assert_eq!(unwrap_angle(-90.0, 0.0), 0.0);
    assert_eq!(unwrap_angle(350.0, 10.0), 370.0);
}

#[test]
fn hub_rings_and_plate_edge_are_evenly_spaced() {
    for n in 1..=MAX_SLOTS {
        let l = compute_layout(n);
        let mut edge = HUB_RADIUS;
        for ring in &l.rings {
            assert!((ring.radius - ITEM_SIZE / 2.0 - edge - RING_GAP).abs() < 1e-9, "{n}");
            edge = ring.radius + ITEM_SIZE / 2.0;
        }
        assert!((l.plate - edge - RING_GAP).abs() < 1e-9, "{n}");
    }
}
