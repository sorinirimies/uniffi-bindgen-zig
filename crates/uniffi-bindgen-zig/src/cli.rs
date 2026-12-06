//! Command line interface.

use anyhow::{Context, Result, bail};
use camino::Utf8PathBuf;
use clap::{Parser, Subcommand};

use crate::codegen::{ZigBindingGenerator, write_runtime};

/// Zig bindings generator for UniFFI.
#[derive(Debug, Parser)]
#[command(name = "uniffi-bindgen-zig", version)]
pub(crate) struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Generate Zig bindings.
    Generate {
        /// A cdylib/staticlib built with UniFFI (library mode), or a UDL file.
        source: Utf8PathBuf,

        /// Directory to write the generated files to.
        #[arg(short, long)]
        out_dir: Option<Utf8PathBuf>,

        /// A `uniffi.toml` that overrides the one in the crate.
        #[arg(short, long)]
        config: Option<Utf8PathBuf>,

        /// Only generate bindings for this crate (library mode).
        #[arg(long = "crate")]
        crate_name: Option<String>,

        /// The library to read definitions from when `source` is a UDL file.
        #[arg(long)]
        library: Option<Utf8PathBuf>,

        /// Do not run `clang-format` on the output.
        #[arg(long)]
        no_format: bool,

        /// Do not include dependencies when running `cargo metadata`.
        #[arg(long)]
        metadata_no_deps: bool,
    },
    /// Write only the runtime header, for projects that generate through another tool.
    Runtime {
        /// Directory to write `uniffi.zig` to.
        out_dir: Utf8PathBuf,
    },
}

/// Parses the process arguments and runs the command.
pub fn run() -> Result<()> {
    execute(Cli::parse())
}

fn execute(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Generate {
            source,
            out_dir,
            config,
            crate_name,
            library,
            no_format,
            metadata_no_deps,
        } => generate(
            &source,
            out_dir,
            config.as_deref(),
            crate_name,
            library.as_deref(),
            !no_format,
            metadata_no_deps,
        ),
        Command::Runtime { out_dir } => write_runtime(&out_dir),
    }
}

fn generate(
    source: &camino::Utf8Path,
    out_dir: Option<Utf8PathBuf>,
    config: Option<&camino::Utf8Path>,
    crate_name: Option<String>,
    library: Option<&camino::Utf8Path>,
    format: bool,
    metadata_no_deps: bool,
) -> Result<()> {
    // A library carries the definitions of a UDL file too, so with one given
    // the library is the source.
    let source = match library {
        Some(library) if source.extension() == Some("udl") => library,
        _ => source,
    };
    if source.extension() != Some("udl") && !uniffi_bindgen::is_cdylib(source) {
        bail!("`{source}` is neither a library nor a .udl file");
    }
    let out_dir = match out_dir {
        Some(dir) => dir,
        None if source.extension() == Some("udl") => source
            .parent()
            .map(camino::Utf8Path::to_path_buf)
            .context("--out-dir is required")?,
        None => bail!("--out-dir is required when generating from a library"),
    };
    crate::bindgen::generate(
        &ZigBindingGenerator,
        &crate::bindgen::GenerateRequest {
            source,
            out_dir: &out_dir,
            config,
            crate_filter: crate_name.as_deref(),
            format,
            metadata_no_deps,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("uniffi-bindgen-zig").chain(args.iter().copied()))
    }

    #[test]
    fn generate_parses_every_option() {
        let cli = parse(&[
            "generate",
            "libx.so",
            "--out-dir",
            "out",
            "--config",
            "u.toml",
            "--crate",
            "x",
            "--no-format",
            "--metadata-no-deps",
        ])
        .unwrap();
        let Command::Generate {
            source,
            out_dir,
            config,
            crate_name,
            library,
            no_format,
            metadata_no_deps,
        } = cli.command
        else {
            panic!("expected generate");
        };
        assert_eq!(source, "libx.so");
        assert_eq!(out_dir.as_deref(), Some("out".into()));
        assert_eq!(config.as_deref(), Some("u.toml".into()));
        assert_eq!(crate_name.as_deref(), Some("x"));
        assert_eq!(library, None);
        assert!(no_format && metadata_no_deps);
    }

    #[test]
    fn generate_without_source_is_a_usage_error() {
        assert!(parse(&["generate"]).is_err());
    }

    #[test]
    fn generate_from_library_without_out_dir_is_an_error() {
        let cli = parse(&["generate", "libmissing.so"]).unwrap();
        let error = execute(cli).unwrap_err();
        assert!(
            error.to_string().contains("--out-dir is required"),
            "{error}"
        );
    }
}
