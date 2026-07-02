import Foundation
import AVFoundation

print("Available voices:\n")

for voice in AVSpeechSynthesisVoice.speechVoices() {
    print("\(voice.identifier) | \(voice.name) | \(voice.language)")
}