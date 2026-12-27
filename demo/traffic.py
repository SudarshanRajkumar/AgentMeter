"""Makes visible localhost traffic on port 4321 for demos. Ctrl+C to stop."""

import socket
import threading
import time

server = socket.create_server(("127.0.0.1", 4321))


def echo() -> None:
    connection, _ = server.accept()
    while data := connection.recv(65536):
        connection.sendall(data[: len(data) // 4])


threading.Thread(target=echo, daemon=True).start()
client = socket.create_connection(("127.0.0.1", 4321))
print("Sending traffic on port 4321. Ctrl+C to stop.")
try:
    size = 100
    while True:
        client.sendall(b"x" * size)
        client.recv(65536)
        size = 100 if size > 50_000 else size * 3
        time.sleep(0.3)
except KeyboardInterrupt:
    pass
