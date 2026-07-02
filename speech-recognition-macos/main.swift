
import Foundation
import Speech
import AVFoundation

// Wait until the OS has resolved the authorization status.
let authSem = DispatchSemaphore(value: 0)
SFSpeechRecognizer.requestAuthorization { _ in authSem.signal() }
authSem.wait()

guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: "en-US")),
      recognizer.isAvailable else {
    fputs("ERROR: recognizer not available\n", stderr); exit(1)
}

let engine = AVAudioEngine()
let request = SFSpeechAudioBufferRecognitionRequest()
request.shouldReportPartialResults = true

var tapCount = 0
let node = engine.inputNode
node.installTap(onBus: 0, bufferSize: 1024, format: node.outputFormat(forBus: 0)) { buf, _ in
    request.append(buf)
    tapCount += 1
    if tapCount % 50 == 0 {
        fputs("TAP: \(tapCount) buffers received\n", stderr)
    }
}
try! engine.start()

print("READY")
fflush(stdout)

recognizer.recognitionTask(with: request) { result, error in
    if let r = result {
        let text = r.bestTranscription.formattedString
        if r.isFinal {
            print("FINAL \(text)")
        } else {
            print("PARTIAL \(text)")
        }
        fflush(stdout)
    }
    if let e = error {
        fputs("ERROR: \(e)\n", stderr)
    }
}

RunLoop.main.run()

