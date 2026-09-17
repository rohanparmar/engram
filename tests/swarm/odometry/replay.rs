//! Authenticated transport fixture only. Observation/CAS bytes are captured
//! from actual native Observe; Hello/session delivery is explicitly synthetic.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use engram_inspector_api::swarm::gateway::{GatewayClient, GatewayCredentials};
use prost::Message as _;
use ring::hmac;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinHandle;
use uuid::Uuid;

const DOMAIN: &[u8] = b"engram.swarm-demo/gateway.v1\0";

pub async fn capture_same_tick(
    credentials: &GatewayCredentials,
    robot: Uuid,
) -> Vec<demo::GatewayReply> {
    let (mut a, _) = GatewayClient::connect(credentials).await.unwrap();
    let (mut b, _) = GatewayClient::connect(credentials).await.unwrap();
    let (mut c, _) = GatewayClient::connect(credentials).await.unwrap();
    for _ in 0..32 {
        let observe = || {
            Payload::Observe(demo::GatewayObserve {
                robot_ids: vec![robot.as_bytes().to_vec()],
            })
        };
        let replies = tokio::try_join!(
            a.request(observe()),
            b.request(observe()),
            c.request(observe())
        )
        .unwrap();
        let replies = [replies.0, replies.1, replies.2];
        for i in 0..3 {
            for j in i + 1..3 {
                if replies[i].status.as_ref().unwrap().time
                    == replies[j].status.as_ref().unwrap().time
                {
                    let observation =
                        |reply: &demo::GatewayReply| match reply.result.as_ref().unwrap() {
                            Reply::Observations(v) => v.observations[0].observation_id.clone(),
                            _ => panic!("actual native Observe required"),
                        };
                    assert_ne!(observation(&replies[i]), observation(&replies[j]));
                    return vec![replies[i].clone(), replies[j].clone()];
                }
            }
        }
    }
    panic!("native did not produce two same-tick samples in bounded concurrent capture");
}

pub struct Replay {
    path: PathBuf,
    task: Option<JoinHandle<()>>,
}

impl Replay {
    pub fn start(
        path: &Path,
        secret: [u8; 32],
        boot: Uuid,
        replies: Vec<demo::GatewayReply>,
    ) -> Self {
        let listener = UnixListener::bind(path).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let task = tokio::spawn(async move {
            let key = hmac::Key::new(hmac::HMAC_SHA256, &secret);
            let mut index = 0;
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let reply = &replies[index.min(replies.len() - 1)];
                tokio::time::timeout(Duration::from_secs(5), async {
                    let hello = read(&mut stream, &key).await;
                    let Some(Payload::Hello(request)) = hello.payload.as_ref() else {
                        panic!("Hello required")
                    };
                    send(
                        &mut stream,
                        &key,
                        &hello,
                        boot,
                        demo::GatewayReply {
                            gateway_monotonic_ns: 1,
                            result: Some(Reply::Hello(demo::GatewayHelloReply {
                                client_nonce: request.client_nonce.clone(),
                                adapter_id: "engram-sim/mujoco-swarm-v1".into(),
                                initialized: true,
                                configuration_sha256: reply
                                    .status
                                    .as_ref()
                                    .unwrap()
                                    .configuration_sha256
                                    .clone(),
                            })),
                            ..Default::default()
                        },
                    )
                    .await;
                    let request = read(&mut stream, &key).await;
                    assert!(matches!(request.payload, Some(Payload::Observe(_))));
                    send(&mut stream, &key, &request, boot, reply.clone()).await;
                })
                .await
                .unwrap();
                index += 1;
            }
        });
        Self {
            path: path.to_owned(),
            task: Some(task),
        }
    }

    pub async fn close(mut self) {
        let task = self.task.take().unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
    }
}

impl Drop for Replay {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
        std::fs::remove_file(&self.path).unwrap();
    }
}

async fn read(stream: &mut UnixStream, key: &hmac::Key) -> demo::GatewayFrame {
    let size = stream.read_u32().await.unwrap() as usize;
    assert!((1..=1_048_576).contains(&size));
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes).await.unwrap();
    let mut frame = demo::GatewayFrame::decode(bytes.as_slice()).unwrap();
    assert_eq!(frame.encode_to_vec(), bytes);
    let tag = std::mem::take(&mut frame.authentication_tag);
    let mut preimage = DOMAIN.to_vec();
    preimage.extend(frame.encode_to_vec());
    hmac::verify(key, &preimage, &tag).unwrap();
    frame
}

async fn send(
    stream: &mut UnixStream,
    key: &hmac::Key,
    request: &demo::GatewayFrame,
    boot: Uuid,
    reply: demo::GatewayReply,
) {
    let mut frame = demo::GatewayFrame {
        schema_version: request.schema_version.clone(),
        credential_name: request.credential_name.clone(),
        sequence: request.sequence,
        request_id: request.request_id.clone(),
        gateway_boot_id: boot.as_bytes().to_vec(),
        session_nonce: vec![7; 32],
        authentication_tag: Vec::new(),
        payload: Some(Payload::Reply(reply)),
    };
    let mut preimage = DOMAIN.to_vec();
    preimage.extend(frame.encode_to_vec());
    frame.authentication_tag = hmac::sign(key, &preimage).as_ref().to_vec();
    let bytes = frame.encode_to_vec();
    stream
        .write_u32(bytes.len().try_into().unwrap())
        .await
        .unwrap();
    stream.write_all(&bytes).await.unwrap();
}
