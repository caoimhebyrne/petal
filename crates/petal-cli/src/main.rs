use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, ExitCode},
};

use clap::Parser;
use petal_codegen::codegen;
use tempfile::NamedTempFile;

use crate::diagnostic::print_diagnostics;

mod diagnostic;

#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// Whether the AST generated from the tokens of the file should be dumped to standard output.
    #[arg(long)]
    dump_ast: bool,

    /// Whether the tokens parsed from the file should be dumped to standard output.
    #[arg(long)]
    dump_tokens: bool,

    /// Whether the intermediate representation of the code (before compilation) should be dumped to standard output.
    #[arg(long)]
    dump_ir: bool,

    /// The path that the output should be written to.
    /// If this is not set, the source will be compiled, but the result will not be written anywhere.
    #[arg(short, long)]
    output_path: Option<PathBuf>,

    /// The relative path to the file to read.
    file_path: PathBuf,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let source = fs::read_to_string(&args.file_path).expect("failed to read source file");
    let tokens = petal_lexer::tokenize(&source);

    if args.dump_tokens {
        for token in tokens {
            println!(
                "{:<23} {:>6}..{:<6} {:?}",
                format!("{:?}", token.kind),
                token.span.start(),
                token.span.end(),
                token.span.slice(&source)
            );
        }

        return ExitCode::SUCCESS;
    }

    let parse_result = petal_ast::parse(&source, tokens.collect());

    if args.dump_ast {
        for definition in &parse_result.definitions {
            println!("{definition:#?}");
        }
    }

    print_diagnostics(&source, &args.file_path, &parse_result.diagnostics);
    if !parse_result.can_continue() {
        return ExitCode::FAILURE;
    }

    let check_result = petal_typecheck::check(&parse_result);

    print_diagnostics(&source, &args.file_path, &check_result.diagnostics);
    if !check_result.can_continue() {
        return ExitCode::FAILURE;
    }

    let object = codegen(&check_result, &parse_result.definitions, args.dump_ir);

    if let Some(output_path) = args.output_path {
        let mut object_file = NamedTempFile::new().expect("failed to create temporary file for object");
        object_file.write_all(&object).expect("failed to write object file");

        let link_status = Command::new("cc")
            .arg(object_file.path())
            .arg("-o")
            .arg(&output_path)
            .status()
            .expect("failed to spawn cc to link object");

        if !link_status.success() {
            eprintln!("failed to link {}", object_file.path().display());
            return ExitCode::FAILURE;
        }

        println!(
            "Compiled source file '{}' to executable '{}'",
            args.file_path.display(),
            output_path.display()
        );
    }

    ExitCode::SUCCESS
}
