#!/usr/bin/env python3
"""A bad cable for tools/nat_test.sh: carries frames between two network devices, late, not quite in
order, and not all of them. Usage: slow_line.py DEVICE DEVICE DELAY_MS JITTER_MS LOSS_PERCENT"""
import heapq
import random
import select
import socket
import sys
import time

FRAME = 65_535
a, b = (socket.socket(socket.AF_PACKET, socket.SOCK_RAW, socket.htons(3)) for _ in range(2))
a.bind((sys.argv[1], 0))
b.bind((sys.argv[2], 0))
delay, jitter, loss = (float(x) for x in sys.argv[3:6])
other = {a: b, b: a}
waiting = []
count = 0
while True:
    rest = max(0.0, waiting[0][0] - time.monotonic()) if waiting else 1.0
    for s in select.select([a, b], [], [], rest)[0]:
        frame, where = s.recvfrom(FRAME)
        if where[2] == socket.PACKET_OUTGOING:
            continue
        # (Who asks for whose address it is, gets through: that is not what is tried here.)
        if frame[12:14] == b"\x08\x00" and random.random() * 100 < loss:
            continue
        count += 1
        heapq.heappush(waiting, (time.monotonic() + (delay + random.uniform(-jitter, jitter)) / 1000, count, other[s], frame))
    while waiting and waiting[0][0] <= time.monotonic():
        _, _, to, frame = heapq.heappop(waiting)
        try:
            to.send(frame)
        except OSError:
            pass
