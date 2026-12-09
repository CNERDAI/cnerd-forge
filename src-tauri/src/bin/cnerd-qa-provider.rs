//! Network-free provider process: scripted JSON-RPC, no command execution or credentials.
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, Write},
};
fn emit(value: Value) {
    println!("{value}");
    io::stdout().flush().unwrap();
}
fn complete(thread: &str, turn: &str, status: &str) {
    if status == "completed" {
        emit(
            json!({"method":"item/agentMessage/delta","params":{"threadId":thread,"turnId":turn,"itemId":"answer","delta":"QA STREAM"}}),
        );
        emit(
            json!({"method":"item/completed","params":{"threadId":thread,"turnId":turn,"item":{"id":"answer","type":"agentMessage","text":"QA STREAM"}}}),
        );
    }
    emit(
        json!({"method":"turn/completed","params":{"threadId":thread,"turn":{"id":turn,"status":status}}}),
    );
}
fn main() {
    cnerd_agent_center_lib::native_paths::validate_activation()
        .expect("isolated QA profile required");
    let root = std::env::var_os("CNERD_QA_ROOT").unwrap();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::path::Path::new(&root).join("provider-pids.txt"))
        .unwrap();
    writeln!(log, "{}", std::process::id()).unwrap();
    let mut thread = String::new();
    let mut thread_serial = 0;
    let mut turn = String::new();
    let mut serial = 0;
    for line in io::stdin().lock().lines() {
        let value: Value = serde_json::from_str(&line.unwrap()).expect("JSON-RPC input");
        let id = value.get("id").cloned().unwrap_or(Value::Null);
        match value["method"].as_str().unwrap_or("") {
            "initialize" | "skills/extraRoots/set" => emit(json!({"id":id,"result":{}})),
            "skills/list" => emit(
                json!({"id":id,"result":{"data":[{"skills":[{"name":"operational-integrity"},{"name":"understand-first"},{"name":"common-sense-ui"}]}]}}),
            ),
            "model/list" => emit(
                json!({"id":id,"result":{"data":[{"id":"gpt-6.1-sol","model":"gpt-6.1-sol","displayName":"Scripted QA fixture","isDefault":true,"inputModalities":["text"],"supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"medium"},{"reasoningEffort":"high"},{"reasoningEffort":"xhigh"}]}],"nextCursor":null}}),
            ),
            "thread/start" | "thread/resume" => {
                thread_serial += 1;
                thread = value["params"]["threadId"]
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("qa-thread-{}-{thread_serial}", std::process::id()));
                emit(json!({"id":id,"result":{"thread":{"id":thread}}}));
            }
            "turn/start" => {
                thread = value["params"]["threadId"]
                    .as_str()
                    .expect("thread ID")
                    .to_string();
                serial += 1;
                turn = format!("qa-turn-{serial}");
                emit(json!({"id":id,"result":{"turn":{"id":turn}}}));
                emit(
                    json!({"method":"turn/started","params":{"threadId":thread,"turn":{"id":turn}}}),
                );
                let prompt = value["params"].to_string();
                if prompt.contains("[qa:approval]") {
                    emit(
                        json!({"id":9000+serial,"method":"item/commandExecution/requestApproval","params":{"threadId":thread,"turnId":turn,"command":"echo QA","cwd":std::env::current_dir().unwrap(),"reason":"Scripted approval; no command will be executed"}}),
                    );
                } else if !prompt.contains("[qa:hold]") {
                    complete(&thread, &turn, "completed");
                }
            }
            "turn/interrupt" => {
                emit(json!({"id":id,"result":{}}));
                complete(&thread, &turn, "interrupted");
            }
            "initialized" => {}
            "" if value.get("result").is_some() => {
                complete(
                    &thread,
                    &turn,
                    if value["result"]["decision"] == "accept" {
                        "completed"
                    } else {
                        "failed"
                    },
                );
            }
            _ => {
                if !id.is_null() {
                    emit(
                        json!({"id":id,"error":{"code":-32601,"message":"Unsupported QA fixture RPC"}}),
                    );
                }
            }
        }
    }
}
