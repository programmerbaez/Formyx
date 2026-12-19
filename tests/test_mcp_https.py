"""HTTPS transport smoke test with a fake stdio process; not a native Formyx test."""
import http.client
import json
import os
import pathlib
import shutil
import socket
import ssl
import subprocess
import tempfile
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]


@unittest.skipUnless(os.name == "posix" and shutil.which("node") and shutil.which("openssl"), "Requires POSIX, node and openssl")
class HttpsTransportTests(unittest.TestCase):
    def test_authenticated_session(self):
        with tempfile.TemporaryDirectory() as temp:
            root = pathlib.Path(temp)
            cert, key = root / "cert.pem", root / "key.pem"
            subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                            "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
                            "-keyout", str(key), "-out", str(cert)], check=True,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            executable = root / "fake-formyx"
            executable.write_text("#!/usr/bin/env python3\nimport json,sys\nfor line in sys.stdin:\n r=json.loads(line)\n if 'id' in r: print(json.dumps({'jsonrpc':'2.0','id':r['id'],'result':{'echo':r['method']}}),flush=True)\n")
            executable.chmod(0o700)
            config = root / "config.json"
            config.write_text(json.dumps({"command": str(executable), "args": ["--mcp-remote", "--database", str(root / "db.sqlite3"), "--project", "project"]}))
            with socket.socket() as s:
                s.bind(("127.0.0.1", 0))
                port = s.getsockname()[1]
            token = "test-token-only-not-for-production-123456789"
            env = dict(os.environ, FORMYX_MCP_TOKEN=token, FORMYX_MCP_CONFIG=str(config),
                       FORMYX_MCP_CERT=str(cert), FORMYX_MCP_KEY=str(key), FORMYX_MCP_PORT=str(port))
            process = subprocess.Popen(["node", str(ROOT / "scripts/mcp-https.mjs")], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            context = ssl.create_default_context(cafile=str(cert))
            def request(method, body=None, headers=None):
                conn = http.client.HTTPSConnection("localhost", port, context=context, timeout=3)
                try:
                    conn.request(method, "/mcp", json.dumps(body) if body is not None else None, headers or {})
                    response = conn.getresponse()
                    return response.status, dict(response.getheaders()), response.read()
                finally:
                    conn.close()
            try:
                for _ in range(50):
                    try:
                        status, _, _ = request("POST")
                        break
                    except OSError:
                        time.sleep(.1)
                else:
                    self.fail("Adapter did not start")
                self.assertEqual(status, 401)
                headers = {"Authorization": "Bearer " + token, "Content-Type": "application/json"}
                self.assertEqual(request("POST", {}, dict(headers, Origin="https://untrusted.example"))[0], 403)
                init = {"jsonrpc": "2.0", "id": 1, "method": "initialize"}
                status, returned, body = request("POST", init, headers)
                self.assertEqual(status, 200)
                self.assertEqual(json.loads(body)["result"]["echo"], "initialize")
                session = returned["Mcp-Session-Id"]
                headers["Mcp-Session-Id"] = session
                self.assertEqual(request("POST", {"jsonrpc": "2.0", "method": "notifications/initialized"}, headers)[0], 202)
                self.assertEqual(request("POST", {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}, headers)[0], 200)
                self.assertEqual(request("DELETE", headers=headers)[0], 204)
                self.assertEqual(request("POST", init, headers)[0], 404)
            finally:
                process.terminate()
                try:
                    process.communicate(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.communicate()


if __name__ == "__main__":
    unittest.main()
