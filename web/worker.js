// The engine runs in this worker, so the page stays responsive while it
// reads large archives.
import init, { Session, profiles, version } from "./pkg/verdikt_web.js";

const ready = init();

self.onmessage = async (event) => {
  const message = event.data;
  try {
    await ready;
    if (message.type === "hello") {
      self.postMessage({ type: "hello", version: version(), profiles: profiles() });
      return;
    }
    if (message.type === "analyze") {
      const session = new Session();
      for (const mod of message.mods) {
        if (mod.kind === "archive") {
          session.addArchive(mod.name, new Uint8Array(mod.data));
        } else {
          for (const file of mod.files) {
            session.addFolderFile(mod.name, file.path, new Uint8Array(file.data));
          }
        }
      }
      const json = session.analyze(JSON.stringify(message.options));
      session.free();
      self.postMessage({ type: "result", result: JSON.parse(json) });
    }
  } catch (error) {
    self.postMessage({ type: "error", message: String(error && error.message ? error.message : error) });
  }
};
