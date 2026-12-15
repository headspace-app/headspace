#!/usr/bin/env python3
"""Build a large test repository with `git fast-import`:
scripts/make-big-repo.py <dir> [commits]  (default 100,000 commits, with merges and branches).
"""
import subprocess
import sys

dest = sys.argv[1]
n = int(sys.argv[2]) if len(sys.argv) > 2 else 100_000
subprocess.run(["git", "init", "-q", "-b", "main", dest], check=True)

def stream():
    t = 1_600_000_000
    mark = 0
    main_tip = None
    for i in range(n):
        side = i % 50 == 25  # a short side branch every 50 commits, merged 10 commits later
        mark += 1
        t += 60
        msg = f"Commit {i}: change file {i % 100}".encode()
        yield b"commit refs/heads/main\n"
        yield f"mark :{mark}\n".encode()
        yield f"author Dev {i % 7} <dev{i % 7}@example.com> {t} +0000\n".encode()
        yield f"committer Dev {i % 7} <dev{i % 7}@example.com> {t} +0000\n".encode()
        yield f"data {len(msg)}\n".encode() + msg + b"\n"
        if main_tip:
            yield f"from :{main_tip}\n".encode()
        if i % 50 == 35 and i > 50:
            yield f"merge :{side_tip}\n".encode()
        content = f"line {i}\n".encode()
        yield f"M 644 inline file{i % 100}.txt\ndata {len(content)}\n".encode() + content + b"\n"
        main_tip = mark
        if side:
            for k in range(3):
                mark += 1
                t += 60
                msg = f"Side work {i}.{k}".encode()
                yield f"commit refs/heads/feature/f{i}\nmark :{mark}\n".encode()
                yield f"author Dev 9 <dev9@example.com> {t} +0000\ncommitter Dev 9 <dev9@example.com> {t} +0000\n".encode()
                yield f"data {len(msg)}\n".encode() + msg + b"\n"
                yield f"from :{mark - 1}\n".encode()
                yield f"M 644 inline side{i}.txt\ndata 2\n{k}\n\n".encode()
            side_tip = mark

p = subprocess.Popen(["git", "fast-import", "--quiet"], cwd=dest, stdin=subprocess.PIPE)
for chunk in stream():
    p.stdin.write(chunk)
p.stdin.close()
sys.exit(p.wait())
