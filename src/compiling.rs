mod compile_expression;

use crate::abstract_syntax_tree::{self, ExprType, InitializedVariable, Variable};
use crate::assembling::assembly::ImmediateValue;
use crate::assembling::assembly::{
    ImmediateValue::*,
    Instruction::{self, *},
    Operand::*,
    Register::*,
};
use crate::compiling::compile_expression::{type_size, type_size_stack};
use crate::linking::elf::SegmentType;
use compile_expression::{ExpressionResult::*, compile_expression};
use rand::distr::{Alphanumeric, SampleString};
use std::collections::HashMap;

pub type Program = abstract_syntax_tree::Program<ExprType>;
pub type Function = abstract_syntax_tree::Function<ExprType>;
pub type Statement = abstract_syntax_tree::Statement<ExprType>;

/// Struct containing the raw bytecode and data, still needs to be converted to elf/linked
pub struct CompilationResult {
    pub code: Vec<Instruction>,
    pub data: HashMap<crate::assembling::assembly::Label, Vec<u8>>,
}

struct Environment {
    // Local variables, map from variable name to offset relative to rbp
    local: HashMap<String, i32>,
}

/// name used for main function
const MAIN_LABEL: &str = "main";

/// Generates bytecode section, and string section from AST
pub fn compile(program: Program) -> CompilationResult {
    let mut output = CompilationResult {
        code: vec![],
        data: HashMap::new(),
    };
    compile_program(program, &mut output);
    output
}

/// Compiles the program
/// Outputs code for every variable and function, and code that calls the main function
fn compile_program(program: Program, output: &mut CompilationResult) {
    let Program {
        functions,
        variables,
    } = program;

    output.code.append(&mut vec![
        // argc
        Pop(Register(R14)),
        // Top of the stack now contains the first entry from argv
        // But because we want to to give a pointer to a pointer as argument, we
        // want to use rsp directly instead of popping, as popping would 
        // result in the first argument in argv, instead of the entire list
        Mov(Register(R15), Register(RSP)),
        // Environment variables pointers are located directly after argv list.
        // Pointers to strings of format "VAR=VALUE", list terminated with null
        // Begins at 16+8*argc+%rsp (but -8 as we have already popped argc)
        Mov(Register(R13), Immediate(Literal(8))),
        // TODO: probably shouldn't be using signed multiplication here
        IMul(Register(R13), Register(R14)),
        Add(Register(R13), Immediate(Literal(8))),
        Add(Register(R13), Register(RSP)),
        // Push argc && argv
        Push(Register(R14)),
        Push(Register(R15)),
        // move envp value into the global variable
        Mov(Register(R11), Immediate(Label(format_variable_label("envp"), SegmentType::Data))),
        Mov(Indirect(R11), Register(R13)),
        // Call the main function
        Call(Immediate(Label(MAIN_LABEL.to_string(), SegmentType::Text))),
        //	Move return value of main into exit code argument
        Mov(Register(RDI), Register(RAX)),
        //	sys_exit system call
        Mov(Register(RAX), Immediate(Literal(0x3c))),
        //	syscall
        Syscall,
    ]);

    for variable in variables {
        compile_variable(variable, output);
    }

    for function in functions {
        compile_function(function, output);
    }
}

/// Create label for return section
fn format_return_label(function_name: &str) -> String {
    format!("return+{function_name}")
}

/// Create random label
fn format_random_label(str: &str) -> String {
    let mut label = str.to_string();
    let mut rng = rand::rng();
    Alphanumeric.append_string(&mut rng, &mut label, 20);
    label
}

/// Create label for variable section
fn format_variable_label(identifier: &str) -> String {
    format!("globalvar:{identifier}")
}

/// Compile a global variable declaration
fn compile_variable(variable: InitializedVariable, output: &mut CompilationResult) {
    let size: usize = type_size(&variable.type_) as usize;
    output
        .data
        .insert(format_variable_label(&variable.identifier), vec![0;size]);
}

/// Compile a function definition
fn compile_function(function: Function, output: &mut CompilationResult) {
    let mut env = Environment {
        local: HashMap::new(),
    };
    //rbp=previous saved rbp
    //rbp+8=return address
    //rbp+16=last func arg
    //rbp+24=second to last func arg
    let mut offset: i32 = 16;
    for arg in function.arguments.iter().rev() {
        env.local.insert(arg.identifier.clone(), offset);
        offset += type_size(&arg.type_) as i32;
    }

    // round up size to first multiple of 8, needed to keep stack aligned
    let env_size = ((environment_size(&function.body) + 7) / 8) * 8;

    output.code.append(&mut vec![
        ILabel(function.indentifier.clone()),
        Push(Register(RBP)),
        Mov(Register(RBP), Register(RSP)),
        Sub(Register(RSP), Immediate(Literal(env_size as i64)))
    ]);

    compile_block(&function.body, &function, output, &mut env);

    output.code.append(&mut vec![
        ILabel(format_return_label(&function.indentifier)),
        Add(Register(RSP), Immediate(Literal(env_size as i64))),
        Leave,
        Ret,
    ]);
}

/// Compile a statement
fn compile_statement(
    statement: Statement,
    current_function: &Function,
    output: &mut CompilationResult,
    env: &mut Environment,
) {
    match statement {
        Statement::Declaration(variable) => {
            add_local_variable(variable, env);
        },
        Statement::Expression(expression) => {
            let size = type_size_stack(&expression.1);
            compile_expression(expression, output, env, Value);
            // Expression left result on the stack, pop this
            output
                .code
                .push(Add(Register(RSP), Immediate(Literal(size as i64))));
        }
        Statement::If {
            condition,
            then_branch,
            else_branch,
        } => {
            compile_if_statement(
                condition,
                then_branch,
                else_branch,
                current_function,
                output,
                env,
            );
        }
        Statement::While { condition, body } => {
            compile_while_statement(condition, body, current_function, output, env)
        }
        Statement::Return(expression) => {
            compile_expression(expression, output, env, Value);
            output.code.append(&mut vec![
                // Put expression result into RAX register
                Pop(Register(RAX)),
                // Jump to return code of function
                Jmp(Immediate(ImmediateValue::Label(
                    format_return_label(&current_function.indentifier),
                    SegmentType::Text,
                ))),
            ]);
        }
    }
}

fn compile_if_statement(
    condition: ExprType,
    then_branch: Vec<Statement>,
    else_branch: Vec<Statement>,
    current_function: &Function,
    output: &mut CompilationResult,
    env: &mut Environment,
) {
    // Compile condition
    compile_expression(condition, output, env, Value);
    let end_then_label = format_random_label("end_then+");
    output.code.append(&mut vec![
        // Put condition result into R14 (unfortunately no 8 bit pop)
        Pop(Register(R14)),
        // Cmp to zero
        Cmp(Register(R14B), Immediate(Literal(0))),
        // Jump over then branch if condition is zero
        JE(ImmediateValue::Label(
            end_then_label.clone(),
            SegmentType::Text,
        )),
    ]);

    // Compile then branch
    compile_block(&then_branch, current_function, output, env);

    if else_branch.len() != 0 {
        let end_else_label = format_random_label("end_else+");
        output.code.append(&mut vec![
            // Jump over else branch
            Jmp(Immediate(ImmediateValue::Label(
                end_else_label.clone(),
                SegmentType::Text,
            ))),
            ILabel(end_then_label),
        ]);

        // Compile else branch
        compile_block(&else_branch, current_function, output, env);

        output.code.push(ILabel(end_else_label));
    } else {
        output.code.push(ILabel(end_then_label));
    }
}

fn compile_while_statement(
    condition: ExprType,
    body: Vec<Statement>,
    current_function: &Function,
    output: &mut CompilationResult,
    env: &mut Environment,
) {
    let body_label = format_random_label("while_body+");
    let condition_label = format_random_label("while_condition+");
    output.code.append(&mut vec![
        // Jump to condition
        Jmp(Immediate(ImmediateValue::Label(
            condition_label.clone(),
            SegmentType::Text,
        ))),
        ILabel(body_label.clone()),
    ]);
    compile_block(&body, current_function, output, env);
    output.code.push(ILabel(condition_label));
    compile_expression(condition, output, env, Value);
    output.code.append(&mut vec![
        // Put condition result into R14
        Pop(Register(R14)),
        // Cmp to zero
        Cmp(Register(R14B), Immediate(Literal(0))),
        // Jump to body if condition is not zero
        JNE(ImmediateValue::Label(body_label, SegmentType::Text)),
    ]);
}

fn compile_block(
    statements: &Vec<Statement>,
    current_function: &Function,
    output: &mut CompilationResult,
    env: &mut Environment,
) {
    for statement in statements {
        compile_statement(statement.clone(), &current_function, output, env);
    }
}

fn add_local_variable(Variable{ type_, identifier }: Variable, env: &mut Environment) {
    // Calculate the new offset to rbp, as the current lowest offset minus variable size
    let new_offset = env.local.iter()
        .map(|x | x.1)
        // filter out anything positive addresses, those are function arguments
        .filter(| x | **x < 0).min().unwrap_or(&0) - (type_size(&type_) as i32);
    env.local.insert(identifier, new_offset);
}

// Returns size of local environment in bytes, excluding,
fn environment_size(statements: &Vec<Statement>) -> u64 {
    let mut size: u64 = 0;
    for statement in statements {
        match statement {
            Statement::Declaration(_variable) => size += compile_expression::type_size(&_variable.type_) as u64,
            Statement::Expression(_expression) => {},
            Statement::If { then_branch, else_branch, .. } => {
                size += environment_size(then_branch);
                size += environment_size(else_branch);
            },
            Statement::While { body, .. } => size += environment_size(body),
            Statement::Return(_expression) => {},
        }
    }
    size
}
