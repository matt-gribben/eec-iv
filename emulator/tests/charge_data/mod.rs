//! Test-only access to the same external scenarios used by the bench.
//! Resolve from the package, never from the test process's working directory.
pub struct Scenario(pub &'static str);

impl Scenario {
    pub fn read(&self, name: &str) -> String {
        let path = std::path::Path::new(self.0).join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub fn cell(&self) -> String {
        self.read("cell.toml")
    }

    pub fn shaft(&self) -> String {
        self.read("shaft.toml")
    }

    pub fn loaded_cell(&self) -> String {
        format!("{}\n{}", self.cell(), self.shaft())
    }
}
