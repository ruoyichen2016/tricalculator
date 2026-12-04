use pcgen_engine::Engine;
use pcgen_engine_cases::{joker::JokerCase, EngineCasesExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let case: JokerCase = serde_json::from_str(&std::fs::read_to_string(
        root.join("data/cases/joker.json"),
    )?)?;
    let engine = Engine::new(pcgen_import::compile_toml_source(
        &root.join("data/profiles/wotc_official.toml"),
    )?);
    println!(
        "{}",
        serde_json::to_string_pretty(&engine.audit_joker_case(&case))?
    );
    Ok(())
}
