use pcgen_engine::Engine;
use pcgen_engine_cases::{martial_case::MartialCase, EngineCasesExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let case: MartialCase = serde_json::from_str(&std::fs::read_to_string(
        root.join("data/cases/shadow-pounce.json"),
    )?)?;
    let pack = pcgen_import::compile_toml_source(&root.join("data/profiles/wotc_official.toml"))?;
    let report = Engine::new(pack).audit_martial_case(&case);
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
