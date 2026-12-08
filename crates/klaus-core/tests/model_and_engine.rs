use klaus_core::engine::{next_timed_index, probability_hits};
use klaus_core::model::{
    ClipTransition, GeneratorRole, PerformanceAction, PerformanceEvent, PerformanceLoop, Project,
    SongClipSource, Step, StepState, TrigCondition,
};

#[test]
fn demo_project_has_valid_adjacent_same_type_chains() {
    let project = Project::demo();
    assert_eq!(project.lanes.len(), 8);
    assert_eq!(project.chains.len(), 8);
    assert!(project.chains.iter().all(|chain| chain.lane_ids.len() == 1));
    assert!(project.validate_chains().is_ok());
}

#[test]
fn adjacent_same_type_rows_can_be_linked_and_split_again() {
    let mut project = Project::demo();
    assert!(project.can_link_lane_with_next(0));
    assert!(!project.can_link_lane_with_next(5));
    project
        .link_lane_with_next(0)
        .expect("link adjacent melody rows");
    assert_eq!(project.chains.len(), 7);
    assert_eq!(project.chains[0].lane_ids, vec![0, 1]);
    assert!(project.can_split_chain_for_lane(1));
    project
        .split_chain_for_lane(1)
        .expect("split linked melody rows");
    assert_eq!(project.chains.len(), 8);
    assert_eq!(project.chains[0].lane_ids, vec![0]);
    assert_eq!(project.chains[1].lane_ids, vec![1]);
    assert!(project.validate_chains().is_ok());
}

#[test]
fn topology_changes_preserve_unaffected_scene_patterns() {
    let mut project = Project::demo();
    let unaffected_chain_index = 2;
    let alternate_steps = vec![vec![Step::active_with_pitch(77); 16]];
    let alternate = project
        .add_chain_pattern(
            unaffected_chain_index,
            "UNBEIRRT".to_owned(),
            alternate_steps,
        )
        .expect("add unaffected pattern");
    let scene = project.add_scene("UNBEIRRTE SZENE".to_owned());
    let alternate_id = project.patterns[alternate].id;

    project.link_lane_with_next(0).expect("link unrelated rows");
    let shifted_chain_index = project
        .chains
        .iter()
        .position(|chain| chain.lane_ids == vec![2])
        .expect("unaffected chain remains");
    let scene_pattern_index = project.scenes[scene].pattern_by_chain[shifted_chain_index];
    assert_eq!(project.patterns[scene_pattern_index].id, alternate_id);
}

#[test]
fn generation_plan_is_ready_for_all_lanes_and_future_scenes() {
    let project = Project::demo();
    assert_eq!(
        project.generation_plan.lane_configs.len(),
        project.lanes.len()
    );
    assert_eq!(
        project.generation_plan.lane_configs[6].role,
        GeneratorRole::DrumPulse
    );
    assert_eq!(
        project.generation_plan.lane_configs[7].role,
        GeneratorRole::DrumPercussion
    );
}

#[test]
fn project_round_trip_preserves_musical_state() {
    let mut project = Project::demo();
    project.performance_timeline = vec![
        PerformanceEvent {
            pulse: 0,
            action: PerformanceAction::TransportStart,
        },
        PerformanceEvent {
            pulse: 48,
            action: PerformanceAction::LiveSkip {
                lane: 2,
                step: 11,
                enabled: true,
            },
        },
        PerformanceEvent {
            pulse: 192,
            action: PerformanceAction::TransportStop,
        },
    ];
    project.performance_takes[0].loop_block = Some(PerformanceLoop {
        start_pulse: 0,
        end_pulse: 192,
        passes: 3,
    });
    project.sync_active_performance_take();
    project.add_performance_take(true);
    project.performance_takes[1].name = "NACHTFAHRT VARIANTE".to_owned();
    let scene_id = project.scenes[0].id;
    let timeline_entry = project
        .add_scene_timeline_entry(scene_id)
        .expect("add scene timeline entry");
    project.scene_timeline[timeline_entry].bars = 12;
    let json = project.to_json().expect("serialize project");
    let restored = Project::from_json(&json).expect("deserialize project");
    assert_eq!(restored, project);
}

#[test]
fn performance_takes_can_be_created_switched_and_removed() {
    let mut project = Project::demo();
    project.performance_timeline.push(PerformanceEvent {
        pulse: 24,
        action: PerformanceAction::TransportStart,
    });
    project.sync_active_performance_take();

    let second = project.add_performance_take(false);
    assert_eq!(second, 1);
    assert!(project.performance_timeline.is_empty());

    project.performance_timeline.push(PerformanceEvent {
        pulse: 96,
        action: PerformanceAction::TransportStop,
    });
    project.sync_active_performance_take();
    assert!(project.select_performance_take(0));
    assert_eq!(project.performance_timeline[0].pulse, 24);
    assert!(project.remove_active_performance_take());
    assert_eq!(project.performance_takes.len(), 1);
    assert_eq!(project.performance_timeline[0].pulse, 96);
}

#[test]
fn song_arrangement_accepts_take_and_scene_clips() {
    let mut project = Project::demo();
    let take_id = project.performance_takes[0].id;
    let scene_id = project.scenes[0].id;
    let take_clip = project.add_song_clip(SongClipSource::Take { take_id });
    let scene_clip = project.add_song_clip(SongClipSource::Scene { scene_id });

    project.song_clips[take_clip].bars = 8;
    project.song_clips[take_clip].repeats = 2;
    project.song_clips[take_clip].transpose = 7;
    project.song_clips[scene_clip].transition = ClipTransition::Restart;

    assert_eq!(project.song_clips.len(), 2);
    assert_eq!(project.song_length_pulses(), 20 * 96);
    assert_eq!(project.song_clips[take_clip].transpose, 7);
    assert_eq!(
        project.song_clips[scene_clip].transition,
        ClipTransition::Restart
    );
}

#[test]
fn skipped_steps_are_removed_from_the_timed_cycle() {
    let mut steps = vec![Step::rest(); 4];
    steps[1].state = StepState::Skip;
    steps[2].state = StepState::Skip;
    assert_eq!(next_timed_index(&steps, 0), 3);
    assert_eq!(next_timed_index(&steps, 3), 0);
}

#[test]
fn seeded_probability_is_reproducible() {
    let first: Vec<bool> = (0..32)
        .map(|cycle| probability_hits(58, 2, 7, cycle, 63))
        .collect();
    let second: Vec<bool> = (0..32)
        .map(|cycle| probability_hits(58, 2, 7, cycle, 63))
        .collect();
    assert_eq!(first, second);
    assert!(probability_hits(58, 0, 0, 0, 100));
    assert!(!probability_hits(58, 0, 0, 0, 0));
}

#[test]
fn chain_patterns_can_be_added_activated_and_switched() {
    let mut project = Project::demo();
    project
        .link_lane_with_next(0)
        .expect("prepare a two-row chain");
    assert_eq!(project.patterns.len(), project.chains.len());
    let original_pattern = project.active_pattern_by_chain[0];
    let mut rendered = vec![vec![Step::rest(); 16]; 2];
    rendered[0][0] = Step::active_with_pitch(72);
    let rendered_pattern = project
        .add_chain_pattern(0, "ARP TAKE 02".to_owned(), rendered)
        .expect("add pattern");
    assert_eq!(project.active_pattern_by_chain[0], rendered_pattern);
    assert_eq!(project.lanes[0].steps[0].notes[0].pitch, 72);

    project
        .apply_chain_pattern(0, original_pattern)
        .expect("switch pattern");
    assert_ne!(project.lanes[0].steps[0].notes[0].pitch, 72);
}

#[test]
fn scenes_capture_and_restore_all_chain_patterns() {
    let mut project = Project::demo();
    let original = project.active_pattern_by_chain.clone();
    let alternate_steps = project.chains[0]
        .lane_ids
        .iter()
        .map(|lane_id| project.lanes[*lane_id].steps.clone())
        .collect();
    let alternate = project
        .add_chain_pattern(0, "ALTERNATE".to_owned(), alternate_steps)
        .expect("add pattern");
    let scene = project.add_scene("ALTERNATE SCENE".to_owned());
    assert_eq!(project.scenes[scene].pattern_by_chain[0], alternate);

    project
        .apply_chain_pattern(0, original[0])
        .expect("restore original pattern");
    project.apply_scene(scene).expect("apply scene");
    assert_eq!(project.active_pattern_by_chain[0], alternate);
    assert_eq!(project.active_scene, Some(scene));
}

#[test]
fn scenes_can_be_duplicated_without_sharing_identity() {
    let mut project = Project::demo();
    let source_patterns = project.scenes[0].pattern_by_chain.clone();

    let duplicate = project.duplicate_scene(0).expect("duplicate scene");
    let second_duplicate = project.duplicate_scene(0).expect("duplicate scene again");

    assert_eq!(duplicate, 1);
    assert_eq!(second_duplicate, 1);
    assert_eq!(project.scenes[1].name, "SCENE 01 KOPIE 2");
    assert_eq!(project.scenes[2].name, "SCENE 01 KOPIE");
    assert_ne!(project.scenes[0].id, project.scenes[1].id);
    assert_eq!(project.scenes[1].pattern_by_chain, source_patterns);
    assert_eq!(project.active_scene, Some(second_duplicate));
}

#[test]
fn scene_deletion_keeps_an_active_neighbor_and_protects_the_last_scene() {
    let mut project = Project::demo();
    let duplicate = project.duplicate_scene(0).expect("duplicate scene");

    let active = project.remove_scene(duplicate).expect("remove duplicate");

    assert_eq!(active, 0);
    assert_eq!(project.active_scene, Some(0));
    assert_eq!(project.scenes.len(), 1);
    assert_eq!(
        project
            .remove_scene(0)
            .expect_err("last scene is protected"),
        "Die letzte Szene kann nicht gelöscht werden"
    );
}

#[test]
fn referenced_scenes_cannot_be_deleted() {
    let mut project = Project::demo();
    let performance_scene = project.duplicate_scene(0).expect("performance scene");
    let performance_scene_id = project.scenes[performance_scene].id;
    project.performance_timeline.push(PerformanceEvent {
        pulse: 0,
        action: PerformanceAction::SceneLaunch {
            scene_id: performance_scene_id,
        },
    });
    assert_eq!(
        project
            .remove_scene(performance_scene)
            .expect_err("performance reference is protected"),
        "Szene wird in einem Performance-Take verwendet"
    );

    let composer_scene = project.duplicate_scene(0).expect("composer scene");
    let composer_scene_id = project.scenes[composer_scene].id;
    project.add_song_clip(SongClipSource::Scene {
        scene_id: composer_scene_id,
    });
    assert_eq!(
        project
            .remove_scene(composer_scene)
            .expect_err("composer reference is protected"),
        "Szene wird im Composer verwendet"
    );

    let timeline_scene = project.duplicate_scene(0).expect("timeline scene");
    let timeline_scene_id = project.scenes[timeline_scene].id;
    let entry = project
        .add_scene_timeline_entry(timeline_scene_id)
        .expect("add timeline entry");
    project.scene_timeline[entry].bars = 8;
    assert_eq!(project.scene_timeline_length_pulses(), 8 * 96);
    assert_eq!(
        project
            .remove_scene(timeline_scene)
            .expect_err("timeline reference is protected"),
        "Szene wird in der Szenen-Timeline verwendet"
    );
}

#[test]
fn scene_timeline_entries_keep_order_duration_and_independent_identity() {
    let mut project = Project::demo();
    let scene_id = project.scenes[0].id;
    let first = project
        .add_scene_timeline_entry(scene_id)
        .expect("add first timeline entry");
    project.scene_timeline[first].bars = 6;

    let duplicate = project
        .duplicate_scene_timeline_entry(first)
        .expect("duplicate timeline entry");

    assert_eq!(duplicate, 1);
    assert_ne!(
        project.scene_timeline[first].id,
        project.scene_timeline[duplicate].id
    );
    assert_eq!(project.scene_timeline[duplicate].scene_id, scene_id);
    assert_eq!(project.scene_timeline[duplicate].bars, 6);
    assert_eq!(project.scene_timeline_length_pulses(), 12 * 96);
}

#[test]
fn ab_conditions_fire_in_their_pass_and_clamp_invalid_values() {
    let fired = |condition: TrigCondition| -> Vec<u64> {
        (0..8).filter(|pass| condition.fires(*pass)).collect()
    };
    assert_eq!(fired(TrigCondition::new(1, 2)), vec![0, 2, 4, 6]);
    assert_eq!(fired(TrigCondition::new(2, 2)), vec![1, 3, 5, 7]);
    assert_eq!(fired(TrigCondition::new(3, 4)), vec![2, 6]);
    assert_eq!(fired(TrigCondition::new(1, 8)), vec![0]);

    let clamped = TrigCondition::new(9, 12);
    assert_eq!((clamped.a, clamped.b), (8, 8));
    assert_eq!(TrigCondition::new(0, 1).label(), "1:2");
    // Auch eine von Hand verbogene Projektdatei darf nicht durch null teilen.
    assert!(TrigCondition { a: 0, b: 0 }.fires(0));
}

#[test]
fn steps_without_condition_deserialize_from_older_projects() {
    let json = r#"{"state":"Active","notes":[],"probability":100,"ratchets":1}"#;
    let step: Step = serde_json::from_str(json).expect("Step ohne Bedingung");
    assert_eq!(step.condition, None);
}

#[test]
fn tr8_profile_matches_the_roland_midi_chart() {
    use klaus_core::model::DeviceProfile;
    let tr8 = DeviceProfile::roland_tr8();
    let pitches: Vec<u8> = tr8.drum_notes.iter().map(|note| note.pitch).collect();
    // TR-8 MIDI Implementation Chart 1.10: BD 36, RS 37, SD 38, HC 39, CH 42,
    // LT 43, OH 46, MT 47, CC 49, HT 50, RC 51.
    assert_eq!(pitches, vec![36, 37, 38, 39, 42, 43, 46, 47, 49, 50, 51]);
    assert_eq!(tr8.label_for(46), Some("OH · OPEN HH"));
    assert_eq!(tr8.normalized(), tr8);
}

#[test]
fn chains_without_device_profile_deserialize_from_older_projects() {
    let project = Project::demo();
    let mut value = serde_json::to_value(&project.chains[6]).expect("Kette");
    value
        .as_object_mut()
        .expect("Objekt")
        .remove("device_profile");
    let chain: klaus_core::model::Chain = serde_json::from_value(value).expect("Kette ohne Profil");
    assert_eq!(chain.device_profile, None);
}

#[test]
fn factory_profiles_match_their_sources_and_are_clean() {
    use klaus_core::model::DeviceProfile;
    use klaus_core::presets::factory_device_profiles;
    let pitches = |profile: &DeviceProfile| -> Vec<u8> {
        profile.drum_notes.iter().map(|note| note.pitch).collect()
    };

    // General MIDI Level 1: 47 Percussion-Klänge auf 35–81.
    let gm = DeviceProfile::general_midi();
    assert_eq!(pitches(&gm), (35..=81).collect::<Vec<u8>>());
    assert_eq!(gm.label_for(42), Some("CLOSED HI-HAT"));
    assert_eq!(gm.label_for(46), Some("OPEN HI-HAT"));
    assert_eq!(gm.label_for(56), Some("COWBELL"));
    assert_eq!(gm.label_for(81), Some("OPEN TRIANGLE"));

    let kit = DeviceProfile::general_midi_drumkit();
    assert_eq!(kit.drum_notes.len(), 22);
    assert!(kit.label_for(44).is_some() && kit.label_for(59).is_some());
    assert!(kit.label_for(54).is_none() && kit.label_for(56).is_none());

    // TR-8S Chart 1.10 (2018): gleiche Hauptnoten wie die TR-8.
    assert_eq!(
        pitches(&DeviceProfile::roland_tr8s()),
        pitches(&DeviceProfile::roland_tr8())
    );
    // TR-06 Chart 1.00 (2020).
    assert_eq!(
        pitches(&DeviceProfile::roland_tr06()),
        vec![36, 38, 42, 46, 47, 49, 50]
    );
    // volca beats Chart 1.00 (2013): nur sieben Parts mit Notennummer.
    assert_eq!(
        pitches(&DeviceProfile::korg_volca_beats()),
        vec![36, 38, 39, 42, 43, 46, 50]
    );
    // RD-8 Bedienungsanleitung S. 15.
    let rd8 = DeviceProfile::behringer_rd8();
    assert_eq!(
        pitches(&rd8),
        vec![36, 37, 39, 40, 42, 45, 46, 47, 50, 51, 56]
    );
    assert_eq!(rd8.label_for(40), Some("SNARE"));

    let factory = factory_device_profiles();
    for profile in &factory {
        assert_eq!(&profile.normalized(), profile, "{} unsauber", profile.name);
    }
    let mut names: Vec<&str> = factory.iter().map(|p| p.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), factory.len());
}

#[test]
fn song_markers_stay_sorted_unique_per_bar_and_named() {
    let mut project = Project::demo();
    project.song_markers.clear();
    assert_eq!(project.add_song_marker(8, "  break  "), 0);
    assert_eq!(project.add_song_marker(0, ""), 0);
    assert_eq!(project.song_markers[0].name, "MARKER 02");
    assert_eq!(project.song_markers[1].name, "BREAK");
    assert_eq!(project.song_markers[1].pulse(), 8 * 96);

    // Gleicher Takt: umbenennen statt verdoppeln.
    assert_eq!(project.add_song_marker(8, "drop"), 1);
    assert_eq!(project.song_markers.len(), 2);
    assert_eq!(project.song_markers[1].name, "DROP");
}

#[test]
fn automation_curves_interpolate_and_keep_points_sorted() {
    use klaus_core::model::{AutomationLane, controller_name};
    let mut lane = AutomationLane {
        id: 0,
        chain_id: 0,
        controller: 74,
        points: Vec::new(),
    };
    assert_eq!(lane.value_at(0), None);
    lane.set_point(96, 100);
    lane.set_point(0, 0);
    assert_eq!(lane.value_at(0), Some(0));
    assert_eq!(lane.value_at(48), Some(50));
    assert_eq!(lane.value_at(96), Some(100));
    assert_eq!(
        lane.value_at(5000),
        Some(100),
        "nach dem letzten Punkt bleibt der Wert"
    );

    // Gleiche Position ersetzt; Verschieben sortiert neu.
    assert_eq!(lane.set_point(96, 127), 1);
    assert_eq!(lane.points.len(), 2);
    assert_eq!(lane.move_point(0, 192, 10), Some(1));
    assert_eq!(lane.points[0].pulse, 96);
    assert_eq!(
        lane.value_at(0),
        Some(127),
        "vor dem ersten Punkt gilt dessen Wert"
    );
    assert!(lane.remove_point(0));
    assert!(!lane.remove_point(5));
    assert_eq!(controller_name(74), Some("CUTOFF"));
    assert_eq!(controller_name(3), None);
}

#[test]
fn projects_without_automation_still_load() {
    let mut value = serde_json::to_value(Project::demo()).expect("Projekt");
    value
        .as_object_mut()
        .expect("Objekt")
        .remove("automation_lanes");
    value
        .as_object_mut()
        .expect("Objekt")
        .remove("song_markers");
    let project: Project = serde_json::from_value(value).expect("ohne Automation");
    assert!(project.automation_lanes.is_empty());
    assert!(project.song_markers.is_empty());
}
