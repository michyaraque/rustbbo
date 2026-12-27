use platform::http::{Call, Verb};
use plugins::api::{Body, Method, Request};
use plugins::requests::with_query;

const JSON: &str = "application/json";
const TEXT: &str = "text/plain; charset=utf-8";
const CONTENT_TYPE: &str = "Content-Type";

fn verb_of(method: Method) -> Verb {
    match method {
        Method::Get => Verb::Get,
        Method::Post => Verb::Post,
        Method::Put => Verb::Put,
        Method::Patch => Verb::Patch,
        Method::Delete => Verb::Delete,
    }
}

pub fn call(request: &Request) -> Call {
    let mut headers = request.headers.clone();
    let body = match &request.body {
        Some(Body::Json(json)) => {
            headers.push((CONTENT_TYPE.to_owned(), JSON.to_owned()));
            json.as_bytes().to_vec()
        }
        Some(Body::Text(text)) => {
            headers.push((CONTENT_TYPE.to_owned(), TEXT.to_owned()));
            text.as_bytes().to_vec()
        }
        None => Vec::new(),
    };
    Call { verb: verb_of(request.method), url: with_query(&request.address, &request.query), headers, body }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_becomes_what_travels() {
        let request = Request::patch("https://example.com/a").query("x", "1 2").header("Accept", "application/json").json(&[1]);
        let call = call(&request);
        assert_eq!((call.verb, call.url.as_str(), call.body.as_slice()), (Verb::Patch, "https://example.com/a?x=1%202", b"[1]".as_slice()));
        assert_eq!(call.headers, [("Accept".to_owned(), JSON.to_owned()), (CONTENT_TYPE.to_owned(), JSON.to_owned())]);
        let plain = super::call(&Request::post("https://example.com").text("hi"));
        assert_eq!(plain.headers, [(CONTENT_TYPE.to_owned(), TEXT.to_owned())]);
    }
}
