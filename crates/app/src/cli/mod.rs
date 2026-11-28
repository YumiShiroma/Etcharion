//! Command implementations, grouped by the work they do.

mod automation;
mod compare;
mod convert;
mod diff;
mod export;
mod film;
mod glyphs;
mod inspect;
mod library;
mod load;
mod locale;
mod net;
mod netlist_file;
mod panel;
mod release;
mod render;
mod schema;
mod source;

pub(crate) use automation::*;
pub(crate) use compare::compare_artwork;
pub(crate) use convert::*;
pub(crate) use diff::diff;
pub(crate) use film::{film, film_release_flag};
pub(crate) use glyphs::glyphs;
pub(crate) use inspect::*;
pub(crate) use library::library;
pub(crate) use load::*;
pub(crate) use locale::offered_language;
pub(crate) use net::*;
pub(crate) use panel::panel;
pub(crate) use release::release;
pub(crate) use render::*;
pub(crate) use schema::schema;

#[cfg(test)]
mod tests;

/// Loads a profile from the one explicit source the CLI accepts: a JSON file.
///
/// The message names both places a profile can come from, because a user who
/// types `--profile jlcpcb` has met the old identifier table and needs to know
/// where the replacement lives.
pub(crate) fn load_profile(path: &str) -> Result<etcharion_dfm::Profile, String> {
    etcharion_dfm::Profile::read(std::path::Path::new(path)).map_err(|error| {
        format!(
            "{error}; a profile comes from the app's profile store or from a JSON file passed with --profile"
        )
    })
}

/// The `assembly` command: an assembly drawing of a board.
pub(crate) fn assembly(args: &[String]) -> i32 {
    let mut path: Option<std::path::PathBuf> = None;
    let mut output: Option<std::path::PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let Some(value) = args.get(index + 1) else {
                    eprintln!("-o needs a PDF path");
                    return 2;
                };
                output = Some(std::path::PathBuf::from(value));
                index += 2;
            }
            other if other.starts_with("--") => {
                eprintln!("unknown option `{other}`");
                return 2;
            }
            other => {
                path = Some(std::path::PathBuf::from(other));
                index += 1;
            }
        }
    }
    let Some(path) = path else {
        eprintln!("assembly needs a file or directory");
        return 2;
    };
    let Some(output) = output else {
        eprintln!("assembly needs -o <file.pdf>");
        return 2;
    };
    let loaded = match load(&path) {
        Ok(loaded) => loaded,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let options = crate::drawing::DrawingOptions::new(&loaded.board, loaded.board_name, output);
    match crate::drawing::write_assembly_drawing(&loaded.board, &options) {
        Ok(path) => {
            println!(
                "assembly: {} layers -> {}",
                options.layers.len(),
                path.display()
            );
            0
        }
        Err(message) => {
            eprintln!("assembly: {message}");
            1
        }
    }
}
