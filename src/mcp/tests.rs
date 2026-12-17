use super::server::handle;
use super::*;

struct Echo;

impl Tool for Echo {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "echo",
            description: "d",
            schema: json!({"type": "object"}),
            read_only: true,
        }
    }

    fn call(&self, args: &Value) -> ToolOutput {
        match args["text"].as_str() {
            Some(text) => ToolOutput::text(text),
            None => ToolOutput::error("thiếu text"),
        }
    }
}

struct Boom;

impl Tool for Boom {
    fn spec(&self) -> ToolSpec {
        ToolSpec { name: "boom", description: "d", schema: json!({"type": "object"}), read_only: true }
    }

    fn call(&self, _: &Value) -> ToolOutput {
        panic!("test panic")
    }
}

#[test]
fn a_panicking_tool_fails_one_call_not_the_server() {
    let tools: Vec<Box<dyn Tool>> = vec![Box::new(Boom), Box::new(Echo)];
    let call = |name: &str| {
        let request = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": name, "arguments": {"text": "ok"}}});
        serde_json::from_str::<Value>(&handle(&tools, &request.to_string()).unwrap()).unwrap()
    };
    assert_eq!(call("boom")["result"]["isError"], true);
    assert_eq!(call("echo")["result"]["isError"], false);
}

fn ask(request: Value) -> Option<Value> {
    let tools: Vec<Box<dyn Tool>> = vec![Box::new(Echo)];
    handle(&tools, &request.to_string()).map(|reply| serde_json::from_str(&reply).unwrap())
}

#[test]
fn initialize_echoes_the_protocol_and_offers_tools() {
    let reply = ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}})).unwrap();
    assert_eq!(reply["id"], 1);
    assert_eq!(reply["result"]["protocolVersion"], "2024-11-05");
    assert!(reply["result"]["capabilities"]["tools"].is_object());
    assert_eq!(reply["result"]["serverInfo"]["name"], "docsift");
}

#[test]
fn notifications_get_no_reply() {
    assert!(ask(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
}

#[test]
fn tools_list_carries_schema_and_read_only_hint() {
    let reply = ask(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
    let tool = &reply["result"]["tools"][0];
    assert_eq!(tool["name"], "echo");
    assert_eq!(tool["inputSchema"]["type"], "object");
    assert_eq!(tool["annotations"]["readOnlyHint"], true);
}

#[test]
fn tool_calls_return_text_and_flag_tool_errors() {
    let call = |arguments: Value| {
        ask(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "echo", "arguments": arguments}})).unwrap()
    };
    let ok = call(json!({"text": "xin chào"}));
    assert_eq!(
        ok["result"]["content"][0],
        json!({"type": "text", "text": "xin chào"})
    );
    assert_eq!(ok["result"]["isError"], false);
    let bad = call(json!({}));
    assert_eq!(bad["result"]["isError"], true);
}

#[test]
fn images_are_sent_as_base64_with_their_mime_type() {
    let image = Content::Image {
        bytes: vec![0, 1, 2, 255],
        mime: "image/png",
    };
    assert_eq!(
        image.to_json(),
        json!({"type": "image", "data": "AAEC/w==", "mimeType": "image/png"})
    );
}

#[test]
fn long_text_is_cut_under_the_app_limit_and_says_so() {
    let Content::Text(text) = &ToolOutput::text("ố".repeat(30_000)).content[0] else {
        panic!("not text");
    };
    assert!(text.chars().count() < 20_000 && text.ends_with("use search)]"));
    let Content::Text(short) = &ToolOutput::text("ngắn").content[0] else {
        panic!("not text");
    };
    assert_eq!(short, "ngắn");
}

#[test]
fn bad_input_gets_protocol_errors() {
    let tools: Vec<Box<dyn Tool>> = vec![Box::new(Echo)];
    let broken: Value = serde_json::from_str(&handle(&tools, "{khong phai json").unwrap()).unwrap();
    assert_eq!(broken["error"]["code"], -32700);
    assert!(broken["id"].is_null());
    assert_eq!(
        ask(json!({"jsonrpc": "2.0", "id": 4, "method": "nope"})).unwrap()["error"]["code"],
        -32601
    );
    let unknown = ask(
        json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "missing"}}),
    )
    .unwrap();
    assert_eq!(unknown["error"]["code"], -32602);
}
