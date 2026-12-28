// @MARK@ Do not edit.
//! The methods with streams, from gRPC to Link and back: each item is passed on as it comes. A backend that takes its answers slowly slows the device, and a device that
//! takes its requests slowly slows the backend. A backend that goes away cancels the call.

use crate::bridge::{Answer, Bridge, patience, status};
use crate::service::servicex::{Context, ResponseStream};
use prost::Message;
use std::marker::PhantomData;
use std::pin::Pin;
use std::task::{Context as Task, Poll};
use tokio::sync::mpsc::{Receiver, channel};
use tonic::codegen::tokio_stream::Stream;
use tonic::{Status, Streaming};
use tpp_link_host::{Answers, Failure, Method, Push};

/// The answers of the device as messages.
struct Messages<R> {
    answers: Answers,
    method: &'static Method,
    message: PhantomData<fn() -> R>,
}

impl<R: Message + Default> Stream for Messages<R> {
    type Item = Result<R, Status>;

    fn poll_next(mut self: Pin<&mut Self>, task: &mut Task<'_>) -> Poll<Option<Self::Item>> {
        let method = self.method;
        self.answers
            .poll_next(task)
            .map(|next| next.map(|answer| Bridge::decode(method, &answer.map_err(status)?)))
    }
}

/// The answers as gRPC wants them.
fn messages<R: Message + Default + 'static>(answers: Answers, method: &'static Method) -> ResponseStream<R> {
    Box::pin(Messages {
        answers,
        method,
        message: PhantomData,
    })
}

impl Bridge {
    /// The handler of a method with one request and a stream of answers. name is the full name of the request message.
    pub fn reply_stream<Q, R>(&self, method: &'static Method, name: &'static str) -> impl Fn(Context, Q) -> Answer<ResponseStream<R>> + Send + Sync + 'static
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
                Ok(messages(bridge.device.answers(method, bytes, patience(&context)).map_err(status)?, method))
            })
        }
    }

    /// The handler of a method with a stream of requests and one answer. name is the full name of the request message.
    pub fn request_stream<Q, R>(&self, method: &'static Method, name: &'static str) -> impl Fn(Context, Streaming<Q>) -> Answer<R> + Send + Sync + 'static
    where
        Q: Message + 'static,
        R: Message + Default + 'static,
    {
        let bridge = self.clone();
        move |context, requests| {
            let bridge = bridge.clone();
            Box::pin(async move {
                let items = bridge.items(requests, name);
                let answers = bridge.device.requests(method, items, patience(&context)).map_err(status)?;
                Self::decode(method, &answers.last().await.map_err(status)?)
            })
        }
    }

    /// The handler of a method with streams in both directions. name is the full name of the request message.
    pub fn both_streams<Q, R>(
        &self,
        method: &'static Method,
        name: &'static str,
    ) -> impl Fn(Context, Streaming<Q>) -> Answer<ResponseStream<R>> + Send + Sync + 'static
    where
        Q: Message + 'static,
        R: Message + Default + 'static,
    {
        let bridge = self.clone();
        move |context, requests| {
            let bridge = bridge.clone();
            Box::pin(async move {
                let items = bridge.items(requests, name);
                Ok(messages(bridge.device.requests(method, items, patience(&context)).map_err(status)?, method))
            })
        }
    }

    /// The requests of a backend as bytes. The task that reads them ends with them, or when the call is over.
    fn items<Q: Message + 'static>(&self, mut requests: Streaming<Q>, name: &'static str) -> Receiver<Push> {
        let bridge = self.clone();
        let (push, items) = channel(1);
        tokio::spawn(async move {
            loop {
                let next = tokio::select! {
                    next = requests.message() => next,
                    () = push.closed() => return,
                };
                let next = match next {
                    Ok(Some(request)) => {
                        let bytes = request.encode_to_vec();
                        bridge.check(name, &bytes).map(|()| Push::Item(bytes))
                    }
                    Ok(None) => Ok(Push::End),
                    Err(refused) => Err(refused), // a request that is wrong, or a backend that went away
                };
                let next = next.unwrap_or_else(|refused| Push::Fail(failure(&refused)));
                let more = matches!(next, Push::Item(_));
                if push.send(next).await.is_err() || !more {
                    return;
                }
            }
        });
        items
    }
}

/// A refusal of this side as the link has it.
fn failure(refused: &Status) -> Failure {
    Failure {
        code: refused.code() as u32,
        message: refused.message().to_owned(),
    }
}
