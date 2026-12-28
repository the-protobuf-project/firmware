// @MARK@ Do not edit.
//! From gRPC to Link and back. The request was checked by the rules of the proto before it comes here. It is encoded again, without the fields that this proto does not
//! know, and its bytes go to the device; the bytes of the answer come back the same way. No field has a name here.

use crate::service::servicex::Context;
use prost::Message;
use prost_reflect::{DescriptorPool, DynamicMessage, Value};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tonic::{Code, Status};
use tpp_link_host::{Device, Failure, Method};

/// The answer of a handler, when it comes.
pub type Answer<R> = Pin<Box<dyn Future<Output = Result<R, Status>> + Send>>;

/// The device, and the proto that the requests are looked at with.
#[derive(Clone)]
pub struct Bridge {
    pub(crate) device: Device,
    pool: Arc<DescriptorPool>,
}

impl Bridge {
    /// A bridge to the device.
    pub fn new(device: Device, pool: DescriptorPool) -> Bridge {
        Bridge { device, pool: Arc::new(pool) }
    }

    /// The handler of a method with one request and one answer. name is the full name of the request message.
    pub fn unary<Q, R>(&self, method: &'static Method, name: &'static str) -> impl Fn(Context, Q) -> Answer<R> + Send + Sync + 'static
    where
        Q: Message + 'static,
        R: Message + Default + 'static,
    {
        let bridge = self.clone();
        move |context, request| {
            let bridge = bridge.clone();
            Box::pin(async move {
                let bytes = request.encode_to_vec();
                bridge.check(name, &bytes)?;
                let answer = bridge.device.call(method, bytes, patience(&context)).await.map_err(status)?;
                Self::decode(method, &answer)
            })
        }
    }

    /// The message in the bytes of an answer.
    pub(crate) fn decode<R: Message + Default>(method: &Method, answer: &[u8]) -> Result<R, Status> {
        R::decode(answer).map_err(|e| Status::internal(format!("the device answered {} with bytes that are no answer: {e}", method.name)))
    }

    /// Refuses a text with a zero byte: on the device a text ends there, so it would take another one than was sent.
    pub(crate) fn check(&self, name: &str, bytes: &[u8]) -> Result<(), Status> {
        let message = self
            .pool
            .get_message_by_name(name)
            .ok_or_else(|| Status::internal(format!("{name} is not in the proto")))?;
        let message = DynamicMessage::decode(message, bytes).map_err(|e| Status::internal(e.to_string()))?;
        if zero(&Value::Message(message)) {
            return Err(Status::invalid_argument("a text has a zero byte, which the device cannot take"));
        }
        Ok(())
    }
}

/// True when a text in the value has a zero byte.
fn zero(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('\0'),
        Value::Message(m) => m.fields().any(|(_, v)| zero(v)),
        Value::List(all) => all.iter().any(zero),
        _ => false,
    }
}

/// How long the backend waits, when it says so: a number and a unit in the header `grpc-timeout`.
pub(crate) fn patience(context: &Context) -> Option<Duration> {
    let text = context.metadata.get("grpc-timeout")?.to_str().ok()?;
    let (number, unit) = text.split_at_checked(text.len().checked_sub(1)?)?;
    let number: u32 = number.parse().ok()?;
    let one = match unit {
        "H" => Duration::from_secs(3600),
        "M" => Duration::from_secs(60),
        "S" => Duration::from_secs(1),
        "m" => Duration::from_millis(1),
        "u" => Duration::from_micros(1),
        "n" => Duration::from_nanos(1),
        _ => return None,
    };
    one.checked_mul(number)
}

/// The failure of a call as gRPC has it: the numbers are the same.
pub(crate) fn status(failure: Failure) -> Status {
    Status::new(Code::from_i32(i32::try_from(failure.code).unwrap_or(2)), failure.message)
}
