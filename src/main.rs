use std::io::{self, BufRead, BufReader, BufWriter, Write}; // Write added — fixes E0599
use std::net::{TcpListener, TcpStream};
use std::thread;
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
        // conn.set_read_timeout(Some(Duration::new(10, 0)))?;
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
        write!(self.writer, "{}", message)?; // works now that Write is in scope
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
        self.messages.push(message.clone());
        println!(
            "Receiving message from {} to {} at {:?}",
            message.from, message.to, message.date
        );
        cloned
    }

    fn outgoing(&mut self, message: &str) -> Message {
        let message = Message {
            from: self.local_addr.clone(),
            to: self.remote_addr.clone(),
            content: vec![String::from(message)],
            date: Instant::now(),
        };
        let cloned = message.clone();
        self.messages.push(message.clone());
        println!(
            "Sending message from {} to {} at {:?}",
            message.from, message.to, message.date
        );
        cloned
    }

    fn analyze_and_respond(&mut self, message: Message) -> io::Result<()> {
        if let Some(content) = message.content.first() {
            self.talk(content)?;
        }
        Ok(())
    }

    // listen() removed — see chat() below for why.

    fn chat(&mut self) {
        let welcome = format!("welcome {} to the show !!!\n", self.remote_addr);
        if self.talk(&welcome).is_err() {
            eprintln!("closing the connection from {}", self.remote_addr);
            return;
        }

        // Why read_line instead of returning impl Iterator<Item=…> from listen():
        //
        // BufRead::lines() consumes the reader (fn lines(self)), so calling
        // self.reader.lines() would *move* self.reader out of the struct — illegal
        // behind &mut self (E0507).
        //
        // Using (&mut self.reader).lines() avoids the move, but then the iterator
        // holds a mutable borrow of self for its whole lifetime, making any call
        // to self.incoming() or self.analyze_and_respond() inside the loop a
        // second simultaneous mutable borrow (E0499 / E0502).
        //
        // read_line() borrows self.reader only for the duration of each call, so
        // the borrow is released before we touch the rest of self.
        let mut line = String::new();
        loop {
            line.clear();
            match self.reader.read_line(&mut line) {
                Ok(0) => break, // clean EOF / connection closed
                Ok(_) => {
                    // trim_end removes the trailing \n/\r\n from the wire
                    let trimmed = line.trim_end().to_string();
                    let message = self.incoming(&trimmed);
                    if let Err(e) = self.analyze_and_respond(message) {
                        eprintln!("error responding to {}: {}", self.remote_addr, e);
                    }
                }
                Err(e) => {
                    eprintln!(
                        "got an error while listening to {}: {}",
                        self.remote_addr, e
                    );
                    break;
                }
            }
        }
    }
}

fn handle_client(mut peer: Peer) {
    println!(
        "client {} arrived at the show at {:?}",
        peer.remote_addr,
        Instant::now()
    );
    peer.chat();
}

fn main() {
    let listen_addr = "0.0.0.0:9000";
    let listener = TcpListener::bind(listen_addr)
        .unwrap_or_else(|_| panic!("cannot bind the listener on port {listen_addr}"));
    println!("the server has started and is running at {}", listen_addr);

    for conn in listener.incoming() {
        match conn {
            Ok(conn) => match Peer::build(conn) {
                Ok(peer) => {
                    let _join_handle = thread::spawn(move || {
                        println!("spawning thread for client {}", peer.remote_addr);
                        handle_client(peer);
                    });
                }
                Err(_) => {
                    eprintln!("there is an error while creating a peer");
                }
            },
            Err(_) => {
                eprintln!("Got a connection error");
            }
        }
    }
}
