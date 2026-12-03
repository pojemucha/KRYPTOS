use libp2p::{
    identity, mdns, noise,
    swarm::SwarmEvent,
    tcp, yamux, PeerId, Swarm,
};
use futures::StreamExt;
use std::time::Duration;

/// Событие, которое сеть отправляет в UI.
#[derive(Debug, Clone)]
pub enum NetEvent {
    /// Найден пир в LAN.
    PeerDiscovered { peer_id: String, addr: String },
    /// Пир пропал из LAN.
    PeerExpired { peer_id: String },
}

/// Запускает mDNS-сканер в фоновом потоке.
/// Возвращает `tokio::sync::mpsc::Receiver<NetEvent>` для чтения событий.
pub fn spawn_mdns_scanner() -> tokio::sync::mpsc::Receiver<NetEvent> {
    let (tx, rx) = tokio::sync::mpsc::channel(64);

    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(async move {
            let id_keys = identity::Keypair::generate_ed25519();
            let peer_id = PeerId::from(id_keys.public());

            let mut swarm = libp2p::SwarmBuilder::with_existing_identity(id_keys)
                .with_tokio()
                .with_tcp(
                    tcp::Config::default(),
                    noise::Config::new,
                    yamux::Config::default,
                )
                .expect("tcp transport")
                .with_behaviour(|key| {
                    let mdns_config = mdns::Config {
                        query_interval: Duration::from_secs(30), // чаще, чем дефолтные 5 минут
                        ..Default::default()
                    };
                    mdns::tokio::Behaviour::new(mdns_config, key.public().to_peer_id())
                        .expect("mdns behaviour")
                })
                .expect("behaviour")
                .build();

            swarm
                .listen_on("/ip4/0.0.0.0/tcp/0".parse().unwrap())
                .expect("listen");

            loop {
                match swarm.select_next_some().await {
                    SwarmEvent::Behaviour(mdns::Event::Discovered(peers)) => {
                        for (peer, addr) in peers {
                            let event = NetEvent::PeerDiscovered {
                                peer_id: peer.to_string(),
                                addr: addr.to_string(),
                            };
                            if tx.send(event).await.is_err() {
                                return; // UI закрылся
                            }
                        }
                    }
                    SwarmEvent::Behaviour(mdns::Event::Expired(peers)) => {
                        for (peer, _) in peers {
                            let event = NetEvent::PeerExpired {
                                peer_id: peer.to_string(),
                            };
                            if tx.send(event).await.is_err() {
                                return;
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
    });

    rx
}
