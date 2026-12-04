use super::{
    delivery::validate_blast_delivery_inputs, essences::validate_repelling_impact,
    tactics::map_confusion_percentile,
};
use crate::EngineError;
use pcgen_core::{
    class_play::{SceneActor, TargetBody, TargetPath},
    combat::ConfusionBehavior,
    warlock::RepellingImpact,
};

fn actor_at(x: i32, y: i32) -> SceneActor {
    SceneActor {
        body: TargetBody::Living,
        creature_type: "Humanoid".into(),
        dead: false,
        allied: false,
        willing: false,
        unconscious: false,
        x,
        y,
        space: 5,
        touch_reach_feet: 5,
        path: TargetPath::Clear,
    }
}

#[test]
fn blast_delivery_input_bounds_reject_invalid_rolls_and_concealment() {
    assert_eq!(validate_blast_delivery_inputs(1, 0, 0, 0), Ok(()));
    assert_eq!(validate_blast_delivery_inputs(20, 50, 50, 50), Ok(()));

    for args in [
        (0, 0, 0, 0),
        (21, 0, 0, 0),
        (10, 51, 0, 0),
        (10, 0, 51, 0),
        (10, 0, 0, 51),
    ] {
        let err = validate_blast_delivery_inputs(args.0, args.1, args.2, args.3)
            .expect_err("out-of-range blast delivery input must fail");
        assert!(matches!(err, EngineError::InvalidInput(_)));
    }
}

#[test]
fn repelling_impact_validation_checks_geometry_and_collision_dice() {
    let observer = actor_at(0, 0);
    let victim = actor_at(2, 0);

    let full_push = RepellingImpact {
        distance_die: 4,
        travelled_feet: 20,
        destination_x: 6,
        destination_y: 0,
        directly_away: true,
        solid_collision: false,
        collision_dice: vec![],
    };
    assert_eq!(
        validate_repelling_impact(&full_push, &observer, &victim),
        Ok(0)
    );

    let collision_push = RepellingImpact {
        distance_die: 5,
        travelled_feet: 20,
        destination_x: 6,
        destination_y: 0,
        directly_away: true,
        solid_collision: true,
        collision_dice: vec![4, 6],
    };
    assert_eq!(
        validate_repelling_impact(&collision_push, &observer, &victim),
        Ok(10)
    );

    let short_without_collision = RepellingImpact {
        distance_die: 4,
        travelled_feet: 15,
        destination_x: 5,
        destination_y: 0,
        directly_away: true,
        solid_collision: false,
        collision_dice: vec![],
    };
    assert!(matches!(
        validate_repelling_impact(&short_without_collision, &observer, &victim),
        Err(EngineError::InvalidInput(_))
    ));

    let toward_caster = RepellingImpact {
        distance_die: 2,
        travelled_feet: 10,
        destination_x: 0,
        destination_y: 0,
        directly_away: true,
        solid_collision: false,
        collision_dice: vec![],
    };
    assert!(matches!(
        validate_repelling_impact(&toward_caster, &observer, &victim),
        Err(EngineError::InvalidInput(_))
    ));

    let bad_collision_dice = RepellingImpact {
        collision_dice: vec![7, 2],
        ..collision_push
    };
    assert!(matches!(
        validate_repelling_impact(&bad_collision_dice, &observer, &victim),
        Err(EngineError::InvalidInput(_))
    ));
}

#[test]
fn confusion_percentile_maps_every_band_and_rejects_out_of_range() {
    assert_eq!(
        map_confusion_percentile(1),
        Ok(ConfusionBehavior::AttackCaster)
    );
    assert_eq!(
        map_confusion_percentile(10),
        Ok(ConfusionBehavior::AttackCaster)
    );
    assert_eq!(
        map_confusion_percentile(11),
        Ok(ConfusionBehavior::ActNormally)
    );
    assert_eq!(
        map_confusion_percentile(20),
        Ok(ConfusionBehavior::ActNormally)
    );
    assert_eq!(map_confusion_percentile(21), Ok(ConfusionBehavior::Babble));
    assert_eq!(map_confusion_percentile(50), Ok(ConfusionBehavior::Babble));
    assert_eq!(
        map_confusion_percentile(51),
        Ok(ConfusionBehavior::FleeCaster)
    );
    assert_eq!(
        map_confusion_percentile(70),
        Ok(ConfusionBehavior::FleeCaster)
    );
    assert_eq!(
        map_confusion_percentile(71),
        Ok(ConfusionBehavior::AttackNearest)
    );
    assert_eq!(
        map_confusion_percentile(100),
        Ok(ConfusionBehavior::AttackNearest)
    );

    assert!(matches!(
        map_confusion_percentile(0),
        Err(EngineError::InvalidInput(_))
    ));
    assert!(matches!(
        map_confusion_percentile(101),
        Err(EngineError::InvalidInput(_))
    ));
}
