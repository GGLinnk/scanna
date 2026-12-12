//! Verify the opt-in loopback protocols with disposable servers and synthetic pages.

use scanna::{ModelInput, ModelServer, ModelService, NamingModel, Page, ScanProfile};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread::{self, JoinHandle},
    time::Duration,
};

fn service(
    protocol: ModelService,
    replies: Vec<(&'static str, Value)>,
) -> (ModelServer, JoinHandle<Vec<Value>>) {
    service_with_status(
        protocol,
        replies
            .into_iter()
            .map(|(prefix, reply)| (prefix, "200 OK", reply))
            .collect(),
    )
}

fn service_with_status(
    protocol: ModelService,
    replies: Vec<(&'static str, &'static str, Value)>,
) -> (ModelServer, JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let job = thread::spawn(move || {
        let mut requests = Vec::new();
        for (prefix, status, reply) in replies {
            let (mut client, _) = listener.accept().unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(8)))
                .unwrap();
            let mut header = vec![];
            let mut byte = [0];
            while !header.ends_with(b"\r\n\r\n") {
                client.read_exact(&mut byte).unwrap();
                header.push(byte[0]);
            }
            let header = String::from_utf8(header).unwrap();
            assert!(header.starts_with(prefix), "{header}");
            let length = header
                .to_lowercase()
                .lines()
                .find_map(|s| s.strip_prefix("content-length: ").map(str::to_string))
                .unwrap_or_default()
                .parse()
                .unwrap_or(0);
            let mut body = vec![0; length];
            client.read_exact(&mut body).unwrap();
            requests.push(if body.is_empty() {
                Value::Null
            } else {
                serde_json::from_slice(&body).unwrap()
            });
            let status = if reply.is_null() {
                "307 Temporary Redirect\r\nLocation: http://127.0.0.1:1/other"
            } else {
                status
            };
            let payload = reply.to_string();
            write!(client,"HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{payload}",payload.len()).unwrap();
        }
        requests
    });
    (
        ModelServer {
            service: protocol,
            port,
        },
        job,
    )
}

#[test]
fn ollama_lists_running_vision_models_loads_and_respects_text_only() {
    let (server, job) = service(
        ModelService::Ollama,
        vec![
            ("GET /api/tags ", json!({"models":[{"name":"test"}]})),
            ("GET /api/ps ", json!({"models":[{"model":"test"}]})),
            ("POST /api/show ", json!({"capabilities":["vision"]})),
            ("POST /api/generate ", json!({"done":true})),
            (
                "POST /api/chat ",
                json!({"message":{"content":r#"{"type":"Letter","sender":"Léa","date":"2026-03-19"}"#}}),
            ),
        ],
    );
    let list = server.models().unwrap();
    assert_eq!((list[0].loaded, list[0].vision), (Some(true), Some(true)));
    server.load(&list[0].id).unwrap();
    let model = NamingModel {
        server,
        model: "test".into(),
        input: ModelInput::Text,
    };
    let frame = image::DynamicImage::new_rgb8(5, 5);
    let response = model.suggest("A sample", Some(&frame)).unwrap();
    assert_eq!(response.filename(), "2026-03-19 Léa Letter");
    let requests = job.join().unwrap();
    assert!(requests[3]["messages"].is_null());
    let chat = &requests[4];
    assert_eq!(chat["think"], false);
    assert_eq!(chat["options"]["temperature"], 0);
    assert_eq!(chat["format"]["additionalProperties"], false);
    for field in ["title", "sender", "type", "date"] {
        assert_eq!(chat["format"]["properties"][field]["type"], "string");
    }
    let user = &chat["messages"][1];
    assert!(user["content"].as_str().unwrap().contains("A sample"));
    assert!(user["images"].is_null());
}

#[test]
fn studio_filters_embeddings_and_image_only_never_includes_ocr() {
    let (server, job) = service(
        ModelService::Studio,
        vec![
            (
                "GET /api/v1/models ",
                json!({"models":[{"key":"skip","type":"embedding"},{"key":"test","type":"llm","loaded_instances":[],"capabilities":{"vision":true}}]}),
            ),
            ("POST /api/v1/models/load ", json!({"instance_id":"test"})),
            (
                "POST /v1/chat/completions ",
                json!({"choices":[{"message":{"content":r#"{"title":"Test"}"#}}]}),
            ),
        ],
    );
    let list = server.models().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].loaded, list[0].vision), (Some(false), Some(true)));
    server.load(&list[0].id).unwrap();
    let model = NamingModel {
        server,
        model: "test".into(),
        input: ModelInput::Image,
    };
    let frame = image::DynamicImage::new_rgb8(50, 40);
    assert_eq!(
        model.suggest("Excluded text", Some(&frame)).unwrap().title,
        "Test"
    );
    let requests = job.join().unwrap();
    assert!(!requests[2].to_string().contains("Excluded text"));
    assert_eq!(requests[2]["temperature"], 0);
    assert_eq!(requests[2]["response_format"]["type"], "json_schema");
    assert_eq!(
        requests[2]["response_format"]["json_schema"]["strict"],
        true
    );
    assert_eq!(
        requests[2]["response_format"]["json_schema"]["schema"]["additionalProperties"],
        false
    );
    assert!(
        requests[2]["messages"][1]["content"][1]["image_url"]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/jpeg;base64,")
    );
}

#[test]
fn server_data_cannot_supply_path_components_or_redirect_a_document() {
    let (server, job) = service(
        ModelService::Compatible,
        vec![
            ("GET /v1/models ", json!({"data":[{"id":"test"}]})),
            (
                "POST /v1/chat/completions ",
                json!({"choices":[{"message":{"content":r#"{"title":"../../out","sender":"..\\other","type":"../evil"}"#}}]}),
            ),
            ("POST /v1/chat/completions ", Value::Null),
        ],
    );
    assert_eq!(server.models().unwrap()[0].vision, None);
    assert!(server.load("test").is_err());
    let model = NamingModel {
        server,
        model: "test".into(),
        input: ModelInput::Image,
    };
    let dir = tempfile::tempdir().unwrap();
    let mut profile = ScanProfile {
        naming_model: Some(model),
        ..Default::default()
    };
    profile.output.directory = dir.path().to_owned();
    profile.output.template = "{type}/{sender} {title}".into();
    let pages =
        [Page::from_image(image::DynamicImage::new_rgb8(80, 60), "Example".into()).unwrap()];
    let paths = profile.save_batch(&pages, "Test").unwrap();
    assert_eq!(paths[0].parent().unwrap().parent().unwrap(), dir.path());
    assert!(paths[0].is_file());
    assert!(matches!(
        profile.save_batch(&pages, "Test"),
        Err(scanna::DocumentError::Naming(scanna::ModelError::Status(
            307
        )))
    ));
    job.join().unwrap();
}

#[test]
fn older_chat_servers_can_decline_the_schema_without_receiving_extra_inputs() {
    let chat = "POST /v1/chat/completions ";
    let (server, job) = service_with_status(
        ModelService::Compatible,
        vec![
            (
                chat,
                "422 Unprocessable Content",
                json!({"error":{"param":"response_format","code":"unsupported_parameter"}}),
            ),
            (
                chat,
                "200 OK",
                json!({"choices":[{"message":{"content":r#"{"title":"Index"}"#}}]}),
            ),
        ],
    );
    let model = NamingModel {
        server,
        model: "test".into(),
        input: ModelInput::Text,
    };
    let frame = image::DynamicImage::new_rgb8(48, 36);
    assert_eq!(
        model.suggest("A sample", Some(&frame)).unwrap().title,
        "Index"
    );
    let requests = job.join().unwrap();
    let schema = &requests[0]["response_format"]["json_schema"]["schema"];
    assert_eq!(
        schema["required"],
        json!(["title", "sender", "type", "date"])
    );
    assert_eq!(requests[0]["messages"], requests[1]["messages"]);
    assert!(requests[1].get("response_format").is_none());
    assert!(requests[1].get("temperature").is_none());
    assert!(!requests[1].to_string().contains("image_url"));
}

#[test]
fn schema_errors_and_unrelated_rejections_do_not_resend_a_page() {
    let chat = "POST /v1/chat/completions ";
    for error in [
        json!({"error":{"message":"Unsupported model"}}),
        json!({"error":{"param":"response_format","message":"Invalid schema"}}),
        json!({"error":{"message":"Cannot parse document"}}),
    ] {
        let (server, job) = service_with_status(
            ModelService::Compatible,
            vec![(chat, "400 Bad Request", error)],
        );
        let model = NamingModel {
            server,
            model: "test".into(),
            input: ModelInput::Text,
        };
        assert!(matches!(
            model.suggest("A sample", None),
            Err(scanna::ModelError::Status(400))
        ));
        assert_eq!(job.join().unwrap().len(), 1);
    }
}

#[test]
fn a_second_format_rejection_ends_the_request() {
    let chat = "POST /v1/chat/completions ";
    let error = json!({"error":{"message":"The server does not support response_format"}});
    let (server, job) = service_with_status(
        ModelService::Studio,
        vec![(chat, "400 Bad Request", error); 2],
    );
    let model = NamingModel {
        server,
        model: "test".into(),
        input: ModelInput::Text,
    };
    assert!(matches!(
        model.suggest("A sample", None),
        Err(scanna::ModelError::Status(400))
    ));
    assert_eq!(job.join().unwrap().len(), 2);
}
