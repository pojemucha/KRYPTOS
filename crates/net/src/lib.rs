#![allow(unreachable_code)]
use async_trait::async_trait;
use futures::{AsyncReadExt, AsyncWriteExt, StreamExt};
use libp2p::{
    StreamProtocol, identify, identity, mdns,
    multiaddr::Protocol,
    noise,
    request_response::{self, ProtocolSupport},
    swarm::{
        NetworkBehaviour, SwarmEvent,
        dial_opts::{DialOpts, PeerCondition},
    },
    tcp, yamux,
};
use std::collections::HashSet;
use std::time::Duration;

pub use libp2p::PeerId;

/// Generates a random local peer identity; useful for tests and demos.
pub fn random_peer_id() -> PeerId {
    identity::Keypair::generate_ed25519().public().to_peer_id()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct ChatCodec;

#[async_trait]
impl request_response::Codec for ChatCodec {
    type Protocol = StreamProtocol;
    type Request = ChatMessage;
    type Response = ();

    async fn read_request<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
    ) -> std::io::Result<Self::Request>
    where
        T: futures::AsyncRead + Unpin + Send,
    {
        let mut buf = Vec::new();
        io.read_to_end(&mut buf).await?;
        let text = String::from_utf8_lossy(&buf).to_string();
        Ok(ChatMessage { text })
    }

    async fn read_response<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
    ) -> std::io::Result<Self::Response>
    where
        T: futures::AsyncRead + Unpin + Send,
    {
        let mut buf = Vec::new();
        io.read_to_end(&mut buf).await?;
        Ok(())
    }

    async fn write_request<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
        req: Self::Request,
    ) -> std::io::Result<()>
    where
        T: futures::AsyncWrite + Unpin + Send,
    {
        io.write_all(req.text.as_bytes()).await?;
        io.close().await?;
        Ok(())
    }

    async fn write_response<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
        _: Self::Response,
    ) -> std::io::Result<()>
    where
        T: futures::AsyncWrite + Unpin + Send,
    {
        io.close().await?;
        Ok(())
    }
}
#[allow(unreachable_code)]
#[derive(NetworkBehaviour)]
pub struct ChatBehaviour {
    pub mdns: mdns::tokio::Behaviour,
    pub identify: identify::Behaviour,
    pub chat: request_response::Behaviour<ChatCodec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetEvent {
    PeerDiscovered { peer_id: String, addr: String },
    PeerExpired { peer_id: String },
    MessageReceived { from: String, text: String },
}

pub struct NetHandle {
    pub tx_send: tokio::sync::mpsc::Sender<(PeerId, String)>,
}

pub fn spawn_mdns_scanner() -> (tokio::sync::mpsc::Receiver<NetEvent>, NetHandle) {
    let (tx_event, rx_event) = tokio::sync::mpsc::channel(64);
    let (tx_send, mut rx_send) = tokio::sync::mpsc::channel::<(PeerId, String)>(64);

    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let id_keys = identity::Keypair::generate_ed25519();

            let mut swarm = libp2p::SwarmBuilder::with_existing_identity(id_keys)
                .with_tokio()
                .with_tcp(
                    tcp::Config::default(),
                    noise::Config::new,
                    yamux::Config::default,
                )
                .unwrap()
                .with_behaviour(|key| {
                    let mdns = mdns::tokio::Behaviour::new(
                        mdns::Config {
                            query_interval: Duration::from_secs(5),
                            ..Default::default()
                        },
                        key.public().to_peer_id(),
                    )
                    .unwrap();

                    let chat = request_response::Behaviour::new(
                        [(StreamProtocol::new("/kryptos/chat/1"), ProtocolSupport::Full)],
                        request_response::Config::default(),
                    );

                    let identify = identify::Behaviour::new(identify::Config::new(
                        "/kryptos/id/1.0.0".to_string(),
                        key.public(),
                    ));

                    ChatBehaviour { mdns, chat, identify, }
                })
                .unwrap()
                .with_swarm_config(|cfg| {
                    cfg.with_idle_connection_timeout(Duration::from_secs(600))
                })
                .build();

            swarm
                .listen_on("/ip4/127.0.0.1/tcp/0".parse().unwrap())
                .unwrap();
            swarm
                .listen_on("/ip4/0.0.0.0/tcp/0".parse().unwrap())
                .unwrap();

            eprintln!("[net] Local PeerId: {}", swarm.local_peer_id());

            let mut local_ips = HashSet::new();

            loop {
                tokio::select! {
                    event = swarm.select_next_some() => {
                        match event {

                            SwarmEvent::ConnectionEstablished { peer_id, endpoint, .. } => {
                                eprintln!("[net] Connected to {} via {:?}", peer_id, endpoint);
                                tx_event.send(NetEvent::PeerDiscovered {
                                    peer_id: peer_id.to_string(),
                                    addr: endpoint.get_remote_address().to_string(),
                                }).await.ok();
                            }

                            SwarmEvent::Behaviour(ChatBehaviourEvent::Identify(
                                identify::Event::Received { peer_id, info, .. }
                            )) => {
                                for addr in info.listen_addrs {
                                    let addr_str = addr.to_string();
                                    if addr_str.contains("/ip4/") && !addr_str.contains("/ip4/127.") {
                                        eprintln!("[net] Identify learned addr: {} -> {}", peer_id, addr_str);
                                        swarm.add_peer_address(peer_id, addr);
                                    }
                                }
                            }

                            SwarmEvent::NewListenAddr { address, .. } => {
                                eprintln!("[net] Listening on {}", address);
                                if let Some(ip) = address.iter().find_map(|p| match p {
                                    Protocol::Ip4(ip) if !ip.is_loopback() => Some(ip.to_string()),
                                    _ => None,
                                }) {
                                    local_ips.insert(ip);
                                }
                            }

                            SwarmEvent::OutgoingConnectionError { peer_id, error, .. } => {
                                eprintln!("[net] OutgoingConnectionError to {:?}: {:?}", peer_id, error);
                            }
                            SwarmEvent::Behaviour(ChatBehaviourEvent::Mdns(
                                mdns::Event::Discovered(peers)
                            )) => {
                                let local_peer_id = *swarm.local_peer_id();
                                let mut peers_to_dial = HashSet::new();

                                for (peer, addr) in peers {
                                    let addr_str = addr.to_string();
                                    eprintln!("[net] mDNS discovered: {} -> {}", peer, addr_str);

                                    if addr_str.contains("/ip4/") {
                                        swarm.add_peer_address(peer, addr.clone());

                                        for ip in &local_ips {
                                            let prefix = format!("/ip4/{}/", ip);
                                            if let Some(rest) = addr_str.strip_prefix(&prefix)
                                                && let Ok(local_addr) = format!("/ip4/127.0.0.1/{}", rest).parse() {
                                                    swarm.add_peer_address(peer, local_addr);
                                                }
                                        }

                                        if local_peer_id > peer {
                                            peers_to_dial.insert(peer);
                                        }

                                        tx_event.send(NetEvent::PeerDiscovered {
                                            peer_id: peer.to_string(),
                                            addr: addr_str,
                                        }).await.ok();
                                    }
                                }

                                for peer in peers_to_dial {
                                    let _ = swarm.dial(
                                        DialOpts::peer_id(peer)
                                            .condition(PeerCondition::DisconnectedAndNotDialing)
                                            .build(),
                                    );
                                }
                            }
                            SwarmEvent::Behaviour(ChatBehaviourEvent::Mdns(
                                mdns::Event::Expired(peers)
                            )) => {
                                for (peer, _) in peers {
                                    tx_event.send(NetEvent::PeerExpired {
                                        peer_id: peer.to_string(),
                                    }).await.ok();
                                }
                            }
                            SwarmEvent::Behaviour(ChatBehaviourEvent::Chat(
                                request_response::Event::Message { peer, message:request_response::Message::Request { request, channel, .. }, ..}
                            )) => {

                                    let _ = swarm.behaviour_mut().chat.send_response(channel, ());
                                    tx_event.send(NetEvent::MessageReceived {
                                        from: peer.to_string(),
                                        text: request.text,
                                    }).await.ok();
                                }
                            SwarmEvent::Behaviour(ChatBehaviourEvent::Chat(
                                request_response::Event::OutboundFailure { peer, error, .. }
                            )) => {
                                eprintln!("[net] OutboundFailure to {}: {:?}", peer, error);
                            }
                            SwarmEvent::Behaviour(ChatBehaviourEvent::Chat(
                                request_response::Event::InboundFailure { peer, error, .. }
                            )) => {
                                eprintln!("[net] InboundFailure from {}: {:?}", peer, error);
                            }
                            _ => {}
                        }
                    }
                    Some((peer, text)) = rx_send.recv() => {
                        eprintln!("[net] sending to {}: {}", peer, text);
                        if !swarm.is_connected(&peer) {
                            let _ = swarm.dial(
                                DialOpts::peer_id(peer)
                                    .condition(PeerCondition::DisconnectedAndNotDialing)
                                    .build(),
                            );
                        }
                        swarm.behaviour_mut().chat.send_request(&peer, ChatMessage { text });
                    }
                }
            }
        });
    });

    (rx_event, NetHandle { tx_send })
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::io::Cursor;
    use request_response::Codec;

    fn protocol() -> StreamProtocol {
        StreamProtocol::new("/kryptos/chat/1")
    }

    #[tokio::test]
    async fn codec_round_trips_ascii_message() {
        let mut writer = Cursor::new(Vec::new());
        ChatCodec
            .write_request(
                &protocol(),
                &mut writer,
                ChatMessage {
                    text: "hello lan".to_string(),
                },
            )
            .await
            .unwrap();
        let bytes = writer.into_inner();
        assert_eq!(bytes, b"hello lan".to_vec());

        let mut reader = Cursor::new(bytes);
        let message = ChatCodec
            .read_request(&protocol(), &mut reader)
            .await
            .unwrap();
        assert_eq!(
            message,
            ChatMessage {
                text: "hello lan".to_string()
            }
        );
    }

    #[tokio::test]
    async fn codec_reads_utf8_text() {
        let mut reader = Cursor::new("привет 👋".as_bytes().to_vec());
        let message = ChatCodec
            .read_request(&protocol(), &mut reader)
            .await
            .unwrap();
        assert_eq!(message.text, "привет 👋");
    }

    #[tokio::test]
    async fn codec_read_request_replaces_invalid_utf8() {
        let mut reader = Cursor::new(vec![0xFF, 0xFE, b'o', b'k']);
        let message = ChatCodec
            .read_request(&protocol(), &mut reader)
            .await
            .unwrap();
        assert!(message.text.contains('\u{FFFD}'));
        assert!(message.text.ends_with("ok"));
    }

    #[tokio::test]
    async fn codec_write_response_closes_stream_without_data() {
        let mut writer = Cursor::new(Vec::new());
        ChatCodec
            .write_response(&protocol(), &mut writer, ())
            .await
            .unwrap();
        assert!(writer.into_inner().is_empty());

        let mut reader = Cursor::new(b"ignored".to_vec());
        ChatCodec
            .read_response(&protocol(), &mut reader)
            .await
            .unwrap();
    }
}
