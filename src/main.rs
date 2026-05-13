use std::io::{self, BufRead, BufReader, BufWriter};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::iter::{Iterator};
use std::time::{Duration, Instant};


#[derive(Debug, Clone)]
struct Message {
    to: String,
    from: String,
    content: Vec<String>,
    date: Instant,
}


struct Peer {
    local_addr: String,
    remote_addr: String,
    reader: BufReader<TcpStream>,
    writer: BufWriter<TcpStream>,
    messages: Vec<Message>,
}

impl Peer {
    fn build(conn: TcpStream) -> io::Result<Self> {
        conn.set_read_timeout(Some(Duration::new(10, 0)))?;
        conn.set_write_timeout(Some(Duration::new(30, 0)))?;
        Ok(Peer {
            local_addr: conn.local_addr()?.to_string(),
            remote_addr: conn.peer_addr()?.to_string(),
            reader: BufReader::new(conn.try_clone()?),
            writer: BufWriter::new(conn),
            messages: Vec::new(),
        })
    }

    fn talk(&mut self, message: &str) -> io::Result<()> {
        write!(self.writer, "{}", message)?;
        self.writer.flush()?;
        let _ = self.outgoing(message);
        Ok(())
    }

    fn incoming(&mut self, message: &str) -> Message {
        let message = Message {
            from: self.remote_addr.clone(),
            to: self.local_addr.clone(),
            content: vec![String::from(message)],
            date: Instant::now(),
        };
        let cloned = message.clone();
        self.messages.push(message);
        return cloned;
    }

    fn outgoing(&mut self, message: &str) -> Message {
        let message = Message {
            from: self.local_addr.clone(),
            to: self.remote_addr.clone(),
            content: vec![String::from(message)],
            date: Instant::now(),
        };
        let cloned = message.clone();
        self.messages.push(message);
        return cloned;
    }

    fn analyze_and_respond(&mut self, message: Message) -> io::Result<()> {
        if let Some(message) = message.content.get(0) {
            self.talk(&message)?;
        }
        Ok(())
    }

    fn listen(&mut self) -> impl Iterator<Item = io::Result<Message>> {
        let mut lines = self.reader.lines();
        std::iter::from_fn(move || {
            match lines.next() {
                Some(Ok(message)) => Some(Ok(self.incoming(&message))),
                Some(Err(e)) => Some(Err(e)),
                None => None,
            }
        })
    }

    fn chat(&mut self) {
        let result = self.talk(&format!("welcome {} to the show !!!", self.remote_addr));
        if result.is_err() {
            eprintln!("closing the connection from {}", self.remote_addr);
            return
        }
        for message in self.listen() {
            match message {
                Ok(message) => {
                    self.analyze_and_respond(message);
                },
                Err(e) => {
                    eprintln!("got an error while listerning to {}: {}", self.remote_addr, e);
                }
            }
        } 
    }
}

fn handle_client(mut peer: Peer) {
    println!("client {} arrived at the show at {:?}", peer.remote_addr, Instant::now());
    peer.chat();
}

fn main() {
    let listen_addr = "0.0.0.0:9000";
    let listener = TcpListener::bind(listen_addr)
        .expect(&format!("cannot bind the listener on port {listen_addr}"));
    println!("the server has started and is running at {}", listen_addr);
    for conn in listener.incoming() {
        match conn {
            Ok(conn) => match Peer::build(conn) {
                Ok(peer) => {
                    let _join_handle = thread::spawn(move || {
                        println!("spawning thread for client {}", peer.remote_addr);
                        handle_client(peer);
                    });
                },
                Err(_) => {
                    eprintln!("there is an error while creating a peer");
                    continue;
                },
            },
            Err(_) => {
                eprintln!("Got a connection error");
            }
        }
    }
}
