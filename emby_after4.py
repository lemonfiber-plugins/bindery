"""When one device that goes on with an old password locks an account on Emby, for how long, how long it is open in between, and what helps against it. Nobody signs in meanwhile where that is not the case itself, since a sign-in that works may start the count anew."""
import secrets, sys, threading, time
sys.path.insert(0, sys.argv[1])
from server import EMBY, Server, seen, started

server, FAILED, CAME = Server("emby"), [], []


def held(what, ok, more=""):
    print(f"{'HELD' if ok else 'FAIL'} emby: {what} {more}", flush=True)
    ok or FAILED.append(what)


def tried(name, word, device):
    status, answer = server.call("/Users/AuthenticateByName", "POST", {"Username": name, "Pw": word}, device=device)
    return status, answer.get("AccessToken") if isinstance(answer, dict) else None, "" if status == 200 else str(answer)[:90]


def stretches(answers):
    """The answers one after the other, each kind with how many and from when to when."""
    found = []
    for at, status in answers:
        if found and found[-1][0] == status:
            found[-1][1] += 1
            found[-1][3] = round(at)
        else:
            found.append([status, 1, round(at), round(at)])
    return [tuple(one) for one in found]


def case(name, every, lasting, person=None, helped=None):
    old, new = secrets.token_urlsafe(24), secrets.token_urlsafe(24)
    who = server.made(name, old)
    server.word(who, new)
    called, note, first = name, None, tried(name, new, f"{name}-sofa")
    if helped == "renamed":
        called = name + "-renamed"
        status = server.call(f"/Users/{who}", "POST", {**server.user(who), "Name": called}, token=server.key)[0]
        note = (status, server.user(who)["Name"] == called)
    if helped in ("id", "reported"):
        listed = server.call("/Devices", token=server.key)[1].get("Items", [])
        mine = [one for one in listed if f"{name}-sofa" in (one.get("Id"), one.get("ReportedDeviceId"), one.get("Name"))]
        field = "Id" if helped == "id" else "ReportedDeviceId"
        allowed = [str(one.get(field)) for one in mine]
        note = (server.policy(who, EnableAllDevices=False, EnabledDevices=allowed), [sorted(one) for one in mine][:1], len(allowed), "allowed device before the other begins", tried(called, new, f"{name}-sofa")[::2])
    began, going, answers, own = time.time(), threading.Event(), [], []
    going.set()

    def device():
        while going.is_set():
            at = time.time()
            answers.append((at - began, tried(name, old, f"{name}-tv")[0]))
            time.sleep(max(0, every - (time.time() - at)))

    trying = threading.Thread(target=device)
    trying.start()
    got_in, session = None, first[1]
    while time.time() - began < lasting:
        time.sleep(person or 10)
        if person:
            status, token, why = tried(called, new, f"{name}-sofa")
            own.append((time.time() - began, status))
            if token and got_in is None:
                got_in, session = round(time.time() - began), token
    open_still = server.call("/System/Info", token=session, device=f"{name}-sofa")[0]
    last = tried(called, new, f"{name}-sofa")
    going.clear()
    trying.join()
    CAME.append((name, f"every {every} s", helped, note, "the device's answers", stretches(answers), "the person's", stretches(own), "first in", got_in, "their session at the end", open_still, "the new password at the end", last[0], last[2]))


started(EMBY)
seen("version", server.answers().get("Version"))
server.first_run("owner", secrets.token_urlsafe(24))
cases = [(f"quiet{every}", every, 700) for every in (1, 3, 10, 30, 60)]
cases += [("asks5", 1, 700, 5), ("renamed", 1, 400, 20, "renamed"), ("byid", 1, 400, 20, "id"), ("byreported", 1, 400, 20, "reported")]
threads = [threading.Thread(target=case, args=one) for one in cases]
for thread in threads:
    thread.start()
for thread in threads:
    thread.join()
for one in sorted(CAME, key=str):
    seen("a device that goes on with the old password", one)
held("every case was measured", len(CAME) == len(cases), len(CAME))
raise SystemExit(f"FAILED: {FAILED}" if FAILED else 0)
