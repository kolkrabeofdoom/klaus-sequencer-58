//! Bearbeiten von Performance-Takes in Takt-Bereichen: kopieren, einfügen,
//! überlagern und entfernen. Reine Funktionen ohne Oberfläche.
//!
//! Transport-Start und -Stop markieren Anfang und Ende eines Takes. Sie werden
//! nie kopiert; beim Einfügen und Entfernen wandert der Stop mit dem Rest.

use crate::model::{PerformanceAction, PerformanceEvent, PerformanceLoop};

/// Kopierter Bereich: Ereignisse relativ zum Bereichsanfang plus Länge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeClipboard {
    pub length: u64,
    pub events: Vec<PerformanceEvent>,
}

fn is_transport(action: &PerformanceAction) -> bool {
    matches!(
        action,
        PerformanceAction::TransportStart | PerformanceAction::TransportStop
    )
}

fn sort(events: &mut [PerformanceEvent]) {
    // Stabil, damit Ereignisse auf demselben Puls ihre Reihenfolge behalten.
    events.sort_by_key(|event| event.pulse);
}

/// Kopiert alle Ereignisse in `start..end` (Ende ausgeschlossen).
pub fn copy_range(events: &[PerformanceEvent], start: u64, end: u64) -> TakeClipboard {
    let end = end.max(start);
    TakeClipboard {
        length: end - start,
        events: events
            .iter()
            .filter(|event| (start..end).contains(&event.pulse) && !is_transport(&event.action))
            .map(|event| PerformanceEvent {
                pulse: event.pulse - start,
                action: event.action.clone(),
            })
            .collect(),
    }
}

/// Fügt den Bereich bei `at` ein und schiebt alles ab `at` um seine Länge nach
/// hinten, einschließlich Transport-Stop und Wiederholungsblock.
pub fn insert(
    events: &mut Vec<PerformanceEvent>,
    loop_block: &mut Option<PerformanceLoop>,
    at: u64,
    clipboard: &TakeClipboard,
) {
    if clipboard.length == 0 {
        return;
    }
    for event in events.iter_mut() {
        let fixed_start = event.action == PerformanceAction::TransportStart && event.pulse == 0;
        if event.pulse >= at && !fixed_start {
            event.pulse += clipboard.length;
        }
    }
    if let Some(block) = loop_block {
        if block.start_pulse >= at {
            block.start_pulse += clipboard.length;
        }
        if block.end_pulse > at {
            block.end_pulse += clipboard.length;
        }
    }
    events.extend(clipboard.events.iter().map(|event| PerformanceEvent {
        pulse: event.pulse + at,
        action: event.action.clone(),
    }));
    sort(events);
}

/// Mischt den Bereich bei `at` ein, ohne etwas zu verschieben. Ein identisches
/// Ereignis auf demselben Puls entsteht dabei nicht doppelt.
pub fn overlay(events: &mut Vec<PerformanceEvent>, at: u64, clipboard: &TakeClipboard) {
    for event in &clipboard.events {
        let placed = PerformanceEvent {
            pulse: event.pulse + at,
            action: event.action.clone(),
        };
        if !events.contains(&placed) {
            events.push(placed);
        }
    }
    sort(events);
}

/// Entfernt `start..end` und schließt die Lücke: Spätere Ereignisse, der
/// Transport-Stop und der Wiederholungsblock rücken nach vorn.
pub fn remove_range(
    events: &mut Vec<PerformanceEvent>,
    loop_block: &mut Option<PerformanceLoop>,
    start: u64,
    end: u64,
) {
    if end <= start {
        return;
    }
    let length = end - start;
    events.retain(|event| !(start..end).contains(&event.pulse) || is_transport(&event.action));
    for event in events.iter_mut() {
        if event.pulse >= end {
            event.pulse -= length;
        } else if event.pulse > start && is_transport(&event.action) {
            // Ein Stop mitten im entfernten Bereich landet an dessen Anfang.
            event.pulse = start;
        }
    }
    let shift = |pulse: u64| {
        if pulse >= end {
            pulse - length
        } else {
            pulse.min(start)
        }
    };
    if let Some(block) = loop_block {
        let new_start = shift(block.start_pulse);
        let new_end = shift(block.end_pulse);
        *loop_block = (new_end > new_start).then_some(PerformanceLoop {
            start_pulse: new_start,
            end_pulse: new_end,
            passes: block.passes,
        });
    }
    sort(events);
}

#[cfg(test)]
mod tests {
    use super::{copy_range, insert, overlay, remove_range};
    use crate::model::{PerformanceAction, PerformanceEvent, PerformanceLoop};

    fn event(pulse: u64, action: PerformanceAction) -> PerformanceEvent {
        PerformanceEvent { pulse, action }
    }

    fn skip(step: usize, enabled: bool) -> PerformanceAction {
        PerformanceAction::LiveSkip {
            lane: 0,
            step,
            enabled,
        }
    }

    /// Ein Take über vier Takte: Start, je Takt ein Skip, Stop nach Takt 4.
    fn take() -> Vec<PerformanceEvent> {
        vec![
            event(0, PerformanceAction::TransportStart),
            event(24, skip(1, true)),
            event(120, skip(2, true)),
            event(216, skip(3, true)),
            event(312, skip(4, true)),
            event(384, PerformanceAction::TransportStop),
        ]
    }

    fn pulses(events: &[PerformanceEvent]) -> Vec<u64> {
        events.iter().map(|event| event.pulse).collect()
    }

    #[test]
    fn copying_leaves_out_transport_markers_and_is_relative() {
        let clip = copy_range(&take(), 0, 192);
        assert_eq!(clip.length, 192);
        assert_eq!(pulses(&clip.events), vec![24, 120]);
        assert_eq!(copy_range(&take(), 96, 96).length, 0);
    }

    #[test]
    fn insert_shifts_the_rest_stop_and_loop_block() {
        let mut events = take();
        let mut block = Some(PerformanceLoop {
            start_pulse: 192,
            end_pulse: 384,
            passes: 2,
        });
        let clip = copy_range(&events, 96, 192);
        insert(&mut events, &mut block, 96, &clip);
        assert_eq!(pulses(&events), vec![0, 24, 120, 216, 312, 408, 480]);
        assert_eq!(
            events.last().map(|e| &e.action),
            Some(&PerformanceAction::TransportStop)
        );
        assert_eq!(
            block.map(|b| (b.start_pulse, b.end_pulse)),
            Some((288, 480))
        );

        // Einfügen ganz vorn lässt den Start stehen.
        let mut events = take();
        let mut none = None;
        insert(&mut events, &mut none, 0, &clip);
        assert_eq!(events[0], event(0, PerformanceAction::TransportStart));
        assert_eq!(events[1].pulse, 24);
    }

    #[test]
    fn overlay_merges_without_moving_or_duplicating() {
        let mut events = take();
        let clip = copy_range(&events, 0, 96);
        overlay(&mut events, 96, &clip);
        assert_eq!(pulses(&events), vec![0, 24, 120, 120, 216, 312, 384]);
        let count = events.len();
        overlay(&mut events, 96, &clip);
        assert_eq!(events.len(), count, "nichts doppelt");
    }

    #[test]
    fn removing_a_range_closes_the_gap() {
        let mut events = take();
        let mut block = Some(PerformanceLoop {
            start_pulse: 192,
            end_pulse: 384,
            passes: 3,
        });
        remove_range(&mut events, &mut block, 96, 192);
        assert_eq!(pulses(&events), vec![0, 24, 120, 216, 288]);
        assert_eq!(block.map(|b| (b.start_pulse, b.end_pulse)), Some((96, 288)));

        // Liegt der ganze Block im entfernten Bereich, verschwindet er.
        let mut events = take();
        let mut inner = Some(PerformanceLoop {
            start_pulse: 120,
            end_pulse: 180,
            passes: 2,
        });
        remove_range(&mut events, &mut inner, 96, 192);
        assert_eq!(inner, None);
    }
}
