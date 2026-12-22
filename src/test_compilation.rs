#![cfg(test)]
use std::io::ErrorKind::ExecutableFileBusy;
use rand::distr::{Alphanumeric, SampleString};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::env::set_var;

use crate::assembling::assemble;
use crate::compiling::CompilationResult;
use crate::linking;

static RETRY_LIMIT: u32 = 200;

fn test_full_compiler(program: &str, args: Vec<&str>) -> Result<Output, std::io::Error> {
    let temp_file = &random_file_name();
    crate::compile(program, temp_file);
    test_executable(temp_file, args)
}

pub fn test_assembler(input: CompilationResult) -> Result<Output, std::io::Error> {
    let assembled = assemble(input);
    let linked = linking::elf::create_elf(assembled);
    let temp_file = &random_file_name();
    fs::write(temp_file, linked).expect("failed to write to file");
    test_executable(temp_file, vec![])
}

fn test_executable(path: &Path, args: Vec<&str>) -> Result<Output, std::io::Error> {
    let executable = PermissionsExt::from_mode(0o700);
    fs::set_permissions(path, executable)?;
    let mut output = Command::new(path).args(&args).output();
    let mut retries = 0;
    while let Err(error) = &output && error.kind() == ExecutableFileBusy && retries < RETRY_LIMIT {
        retries += 1;
        output = Command::new(path).args(&args).output();
    }
    return output;
}

fn random_file_name() -> PathBuf {
    let mut path = "/tmp/test_program".to_string();
    let mut rng = rand::rng();
    Alphanumeric.append_string(&mut rng, &mut path, 30);
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hello_world() {
        let program = include_str!("../test_programs/HelloWorld.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "Hello world!\n".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_while() {
        let program = include_str!("../test_programs/StdoutSyscallWhile.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "hahahahaha".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_return_code() {
        let program = include_str!("../test_programs/ReturnCode.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(123));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_simple_function() {
        let program = include_str!("../test_programs/SimpleFunction.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(123));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_stdout_syscall() {
        let program = include_str!("../test_programs/StdoutSyscall.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "Hello World!".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_expression() {
        let program = include_str!("../test_programs/IntegerExpression.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(17));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_bool_expression() {
        let program = include_str!("../test_programs/BoolExpression.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(15));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }
    
    #[test]
    fn test_divexpression() {
        let program = include_str!("../test_programs/DivExpression.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(44));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_binsearch() {
        let program = include_str!("../test_programs/BinSearch.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(16));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_pointers() {
        let program = include_str!("../test_programs/Pointers.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(36));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_negation() {
        let program = include_str!("../test_programs/Negation.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(7));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_casts() {
        let program = include_str!("../test_programs/Casts.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(3));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_array_subscript() {
        let program = include_str!("../test_programs/ArraySubscript.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(198));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_array_subscript2() {
        let program = include_str!("../test_programs/ArraySubscript2.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "EFC".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_alloc() {
        let program = include_str!("../test_programs/Alloc.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "ABC\n".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_64bit_literal() {
        let program = include_str!("../test_programs/64bit_literal.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "true".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_int_array() {
        let program = include_str!("../test_programs/IntArray.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(45));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_digits() {
        let program = include_str!("../test_programs/Digits.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(42));
        assert_eq!(stdout, vec![]);
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_format_int() {
        let program = include_str!("../test_programs/FormatInt.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "1234\n42000\n-44\n-1230497\n".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_echo() {
        let program = include_str!("../test_programs/Echo.poo");
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec!["Hello", "echo!"]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "Hello echo!\n".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }

    #[test]
    fn test_env() {
        let program = include_str!("../test_programs/EnvTest.poo");
        unsafe { set_var("test_env_variable", "test_value"); }
        let Output {
            status,
            stdout,
            stderr,
        } = test_full_compiler(program, vec![]).expect("failed to execute program");
        assert_eq!(status.code(), Some(0));
        assert_eq!(stdout, "test_value".as_bytes().to_vec());
        assert_eq!(stderr, vec![]);
    }
}
