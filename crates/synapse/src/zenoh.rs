use std::marker::PhantomData;

use zenoh::{
    Config, Session,
    bytes::ZBytes,
    handlers::{RingChannel, RingChannelHandler},
    pubsub::{Publisher as ZenohPublisher, Subscriber as ZenohSubscriber},
    sample::Sample,
};

use crate::{
    Error, SomaLogEntry, SomaLogLevel, Topic,
    topics::{SOMA_LOG_BUFFER, SOMA_LOG_KEY_EXPR},
};

#[derive(Clone)]
pub struct Synapse {
    session: Session,
}

impl Synapse {
    pub async fn open() -> Result<Self, Error> {
        let mut config = Config::default();
        config.insert_json5("scouting/multicast/ttl", "2")?;
        let session = zenoh::open(config).await?;
        Ok(Self { session })
    }

    pub async fn publisher<T: Topic>(&self) -> Result<Publisher<T>, Error> {
        let inner = self.session.declare_publisher(T::KEY).await?;
        Ok(Publisher {
            inner,
            topic: PhantomData,
        })
    }

    pub async fn subscriber<T: Topic>(&self) -> Result<Subscriber<T>, Error> {
        let handler = RingChannel::new(T::BUFFER);
        let inner = self
            .session
            .declare_subscriber(T::KEY)
            .with(handler)
            .await?;
        Ok(Subscriber {
            inner,
            topic: PhantomData,
        })
    }

    pub async fn soma_log_subscriber(&self) -> Result<SomaLogSubscriber, Error> {
        let handler = RingChannel::new(SOMA_LOG_BUFFER);
        let inner = self
            .session
            .declare_subscriber(SOMA_LOG_KEY_EXPR)
            .with(handler)
            .await?;
        Ok(SomaLogSubscriber { inner })
    }
}

pub struct Publisher<T: Topic> {
    inner: ZenohPublisher<'static>,
    topic: PhantomData<T>,
}

impl<T: Topic> Publisher<T> {
    pub async fn send(&self, message: T::Message) -> Result<(), Error> {
        self.inner.put(ZBytes::from(T::encode(&message)?)).await?;
        Ok(())
    }
}

pub struct Subscriber<T: Topic> {
    inner: ZenohSubscriber<RingChannelHandler<Sample>>,
    topic: PhantomData<T>,
}

impl<T: Topic> Subscriber<T> {
    pub async fn recv(&self) -> Result<T::Message, Error> {
        let sample = self.inner.recv_async().await?;
        T::decode(&sample.payload().to_bytes())
    }
}

pub struct SomaLogSubscriber {
    inner: ZenohSubscriber<RingChannelHandler<Sample>>,
}

impl SomaLogSubscriber {
    pub async fn recv(&self) -> Result<SomaLogEntry, Error> {
        let sample = self.inner.recv_async().await?;
        let level = SomaLogLevel::from_key_expr(sample.key_expr().as_str())
            .unwrap_or(SomaLogLevel::Info);
        let payload = sample.payload().to_bytes();
        let message = std::string::String::from_utf8_lossy(&payload).into_owned();
        Ok(SomaLogEntry { level, message })
    }
}
