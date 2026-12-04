use pcgen_engine::Engine;
use pcgen_engine_cases::{incarnum_case::IncarnumCase, EngineCasesExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let case: IncarnumCase = serde_json::from_str(&std::fs::read_to_string(
        root.join("data/cases/warforged-umbral.json"),
    )?)?;
    let pack = pcgen_import::compile_toml_source(&root.join("data/profiles/wotc_official.toml"))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&Engine::new(pack).audit_incarnum_case(&case))?
    );
    Ok(())
}
