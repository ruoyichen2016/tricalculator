//! Granted Consumption wound reaction, independent of the PP-stealing aura.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let acquired = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Consumption"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Consumption"));
    if !acquired && d.class_play.psionics.consumption_wound_uses.is_empty() {
        return;
    }
    out.push_str("<details><summary>Consumption mantle: nearby wound reaction</summary><p>When an eligible nearby creature is actually wounded, spend an immediate action and actual psionic focus for five temporary HP lasting up to one minute. This is the mantle's granted ability. It does not steal power points.</p>");
    if let Some((index, event)) = d
        .class_play
        .combat
        .native_damage_events
        .iter()
        .enumerate()
        .next_back()
    {
        out.push_str(&format!(
            "<p>Latest damage event {index}: {}, second {}, damage {}.</p>",
            escape(&event.target),
            event.seconds,
            event.damage
        ));
        if let Some(wound) = &event.wound {
            out.push_str(&format!("<p>Actual HP loss {}, body {:?}, captured distance {} feet; planes {:?} / {:?}.</p>",wound.hit_point_loss,wound.target_body,wound.distance_to_self,wound.self_plane,wound.target_plane));
        } else {
            out.push_str("<p>This event has no supported actual-HP-wound evidence.</p>");
        }
    }
    begin(out, id, d.class_play.revision, "consumption_wound_reaction");
    input(
        out,
        "Latest eligible native damage event index",
        "damage_event",
        "",
        "number",
    );
    input(
        out,
        "Actual immediate trigger and circumstances source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This is the actual immediate wound window; positions and reaction timing are unchanged",
        "actual_immediate_trigger",
        false,
    );
    out.push_str("<button>Spend focus and immediate action for temporary HP</button></form>");
    for record in &d.class_play.psionics.consumption_wound_uses {
        out.push_str(&format!("<p>Damage event {}, wounded {}; five temporary HP granted at {}, original expiry {}, ended {:?}, suppressed remaining HP {:?}. {}</p>",record.damage_event,escape(&record.wounded),record.started,record.expires,record.ended,record.suppressed_hp,escape(&record.source)));
        for source in &record.sources {
            out.push_str(&format!(
                "<p>Consumption source {}: {}</p>",
                escape(&source.class_id),
                escape(&source.acquisition_source)
            ));
        }
    }
    out.push_str("<p>This path supports the latest current living-creature HP wound within ten feet on the same plane. Nonlethal damage, fully absorbed temporary-HP damage, historical events and other body regimes need separate support. Repeated paid uses replace the same pool; they do not add together. Suppression withholds only unspent HP and does not pause expiry.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    engine.consume_nearby_wound(
        d,
        usize::try_from(number(f, "damage_event")?).map_err(|_| "Invalid damage event")?,
        value(f, "source")?,
        f.contains_key("actual_immediate_trigger"),
    )
}
