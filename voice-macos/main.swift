import Foundation
import AVFoundation

class SpeechDelegate: NSObject, AVSpeechSynthesizerDelegate {
    var finished = false
    
    func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
        finished = true
    }
}

let synth = AVSpeechSynthesizer()
let delegate = SpeechDelegate()
synth.delegate = delegate

// Emotion presets
struct Emotion {
    let rate: Float
    let pitch: Float
    let volume: Float
}

// let emotions: [String: Emotion] = [
//     "neutral": Emotion(rate: 0.5, pitch: 1.0, volume: 1.0),
//     "calm": Emotion(rate: 0.45, pitch: 0.9, volume: 0.9),
//     "happy": Emotion(rate: 0.6, pitch: 1.15, volume: 1.0),
//     "confident": Emotion(rate: 0.52, pitch: 1.05, volume: 1.0),
//     "soft": Emotion(rate: 0.4, pitch: 0.85, volume: 0.8),
//     "flirty": Emotion(rate: 0.48, pitch: 1.2, volume: 0.95)
// ]
// AVSpeechSynthesizer rate: 0.0-1.0 where 0.5 is normal speech
// pitch: 0.5-2.0 where 1.0 is normal
let emotions: [String: Emotion] = [
    "neutral": Emotion(rate: AVSpeechUtteranceDefaultSpeechRate, pitch: 1.0, volume: 1.0),
    "calm": Emotion(rate: AVSpeechUtteranceDefaultSpeechRate * 0.95, pitch: 1.0, volume: 0.95),
    "confident": Emotion(rate: AVSpeechUtteranceDefaultSpeechRate * 1.05, pitch: 1.0, volume: 1.0),
    "soft": Emotion(rate: AVSpeechUtteranceDefaultSpeechRate * 0.92, pitch: 1.0, volume: 0.9),
    "assertive": Emotion(rate: AVSpeechUtteranceDefaultSpeechRate * 1.02, pitch: 1.0, volume: 1.0)
]

// Read arguments
// Usage: friday_tts "<text>" "<emotion>"
let args = CommandLine.arguments

guard args.count >= 2 else {
    print("Usage: friday-v3 \"text\" [emotion]")
    exit(1)
}

let text = args[1]
let emotionKey = args.count >= 3 ? args[2] : "neutral"
let emotion = emotions[emotionKey] ?? emotions["neutral"]!

// Comprehensive text preprocessing for optimal TTS pronunciation
func preprocessText(_ input: String) -> String {
    var processed = input
    
    // STEP 1: Normalize whitespace and basic cleanup
    processed = processed.trimmingCharacters(in: .whitespacesAndNewlines)
    processed = processed.replacingOccurrences(of: "\\s+", with: " ", options: .regularExpression)
    
    // STEP 2: Normalize punctuation
    // Multiple punctuation marks
    processed = processed.replacingOccurrences(of: "!{2,}", with: "!", options: .regularExpression)
    processed = processed.replacingOccurrences(of: "\\?{2,}", with: "?", options: .regularExpression)
    processed = processed.replacingOccurrences(of: "\\.{3,}", with: "…", options: .regularExpression)
    
    // Ensure space after punctuation if missing
    processed = processed.replacingOccurrences(of: "([.!?])([A-Za-z])", with: "$1 $2", options: .regularExpression)
    
    // STEP 3: Comprehensive proper noun capitalization
    // All patterns that typically precede names (exhaustive list)
    let namePatterns = [
        // Identity patterns
        "I am ", "I'm ", "my name is ", "my name's ", "name is ", "name's ",
        "called ", "known as ",
        
        // Introduction patterns
        "this is ", "meet ", "introduce ", "introducing ",
        "Hi ", "Hello ", "Hey ", "Greetings ", "Welcome ",
        
        // Communication patterns
        "speaking with ", "talking to ", "talk to ", "spoke to ", "speak to ",
        "tell ", "told ", "telling ", "ask ", "asked ", "asking ",
        "said ", "says ", "saying ",
        
        // Relationship patterns
        "from ", "by ", "with ", "to ", "for ",
        "see ", "saw ", "seen ", "know ", "knew ", "known ",
        "met ", "meeting ", "meets ",
        
        // Possessive/descriptive patterns
        "it's ", "that's ", "he's ", "she's ", "who's ",
        "friend ", "colleague ", "boss ", "manager ",
        "doctor ", "professor ", "mr ", "mrs ", "ms ", "miss ",
        
        // Action patterns
        "thank ", "thanks ", "appreciate ", "love ", "like ",
        "heard ", "listen ", "remember ", "forgot ",
        "contacted ", "reached ", "called ", "emailed "
    ]
    
    for pattern in namePatterns {
        // Match pattern followed by lowercase word (2+ chars)
        let escapedPattern = NSRegularExpression.escapedPattern(for: pattern)
        let regex = try? NSRegularExpression(
            pattern: "\(escapedPattern)([a-z][a-z]+)",
            options: [.caseInsensitive]
        )
        
        if let regex = regex {
            let nsString = processed as NSString
            let results = regex.matches(
                in: processed,
                range: NSRange(location: 0, length: nsString.length)
            )
            
            // Process in reverse to maintain indices
            for match in results.reversed() {
                if match.numberOfRanges >= 2 {
                    let wordRange = match.range(at: 1)
                    if let range = Range(wordRange, in: processed) {
                        let word = String(processed[range])
                        // Only capitalize if it's not a common word
                        if !isCommonWord(word.lowercased()) {
                            processed.replaceSubrange(range, with: word.capitalized)
                        }
                    }
                }
            }
        }
    }
    
    // STEP 4: Capitalize after sentence boundaries
    let sentenceBoundaries = try? NSRegularExpression(
        pattern: "(^|[.!?]\\s+)([a-z])",
        options: []
    )
    
    if let regex = sentenceBoundaries {
        let nsString = processed as NSString
        let results = regex.matches(
            in: processed,
            range: NSRange(location: 0, length: nsString.length)
        )
        
        for match in results.reversed() {
            if match.numberOfRanges >= 3 {
                let letterRange = match.range(at: 2)
                if let range = Range(letterRange, in: processed) {
                    let letter = String(processed[range])
                    processed.replaceSubrange(range, with: letter.uppercased())
                }
            }
        }
    }
    
    // STEP 5: Fix common contractions and informal speech
    let contractions: [String: String] = [
        " u ": " you ",
        " ur ": " your ",
        " r ": " are ",
        " y ": " why ",
        " gotta ": " got to ",
        " gonna ": " going to ",
        " wanna ": " want to ",
        " kinda ": " kind of ",
        " sorta ": " sort of ",
        " dunno ": " don't know ",
        " gimme ": " give me ",
        " lemme ": " let me ",
        " gotcha ": " got you ",
        " ya ": " you ",
        " yea ": " yeah "
    ]
    
    for (informal, formal) in contractions {
        processed = processed.replacingOccurrences(
            of: informal,
            with: formal,
            options: .caseInsensitive
        )
    }
    
    // STEP 6: Add prosody hints with punctuation
    // Add pauses after exclamations and questions
    processed = processed.replacingOccurrences(of: "! ", with: "!  ")
    processed = processed.replacingOccurrences(of: "? ", with: "?  ")
    processed = processed.replacingOccurrences(of: ". ", with: ".  ")
    
    // Add comma before common conjunctions for better phrasing
    processed = processed.replacingOccurrences(
        of: " (and|but|or|so|yet) ",
        with: ", $1 ",
        options: .regularExpression
    )
    
    // STEP 7: Handle common ending phrases
    let endingPhrases = [
        "nice to meet you", "good to see you", "pleasure meeting you",
        "talk to you later", "see you soon", "have a nice day",
        "take care", "goodbye", "bye", "thanks", "thank you",
        "you're welcome", "no problem", "my pleasure",
        "catch you later", "see you around", "until next time",
        "have a good one", "have a great day"
    ]
    
    for ending in endingPhrases {
        // Add proper ending punctuation if missing
        let pattern = "\(NSRegularExpression.escapedPattern(for: ending))([!?.]*)\\s*$"
        if let regex = try? NSRegularExpression(pattern: pattern, options: .caseInsensitive) {
            let range = NSRange(processed.startIndex..., in: processed)
            processed = regex.stringByReplacingMatches(
                in: processed,
                range: range,
                withTemplate: "\(ending)."
            )
        }
    }
    
    // STEP 8: Handle numbers and special cases
    // Spell out single digit numbers in speech context
    let digitPattern = try? NSRegularExpression(pattern: "\\b([0-9])\\b", options: [])
    if let regex = digitPattern {
        let digits = ["0": "zero", "1": "one", "2": "two", "3": "three",
                     "4": "four", "5": "five", "6": "six", "7": "seven",
                     "8": "eight", "9": "nine"]
        
        var result = processed
        let matches = regex.matches(in: processed, range: NSRange(processed.startIndex..., in: processed))
        
        for match in matches.reversed() {
            if let range = Range(match.range, in: result) {
                let digit = String(result[range])
                if let word = digits[digit] {
                    result.replaceSubrange(range, with: word)
                }
            }
        }
        processed = result
    }
    
    // STEP 9: Ensure proper spacing before ending punctuation
    processed = processed.replacingOccurrences(of: "\\s+([.!?,;:])", with: "$1", options: .regularExpression)
    
    // STEP 10: Final cleanup - remove extra spaces
    processed = processed.replacingOccurrences(of: "\\s{3,}", with: "  ", options: .regularExpression)
    
    return processed
}

// Helper: Check if word is a common word (not a name)
func isCommonWord(_ word: String) -> Bool {
    let commonWords: Set<String> = [
        "the", "a", "an", "and", "or", "but", "in", "on", "at", "to", "for",
        "of", "with", "by", "from", "up", "about", "into", "through", "over",
        "is", "am", "are", "was", "were", "be", "been", "being",
        "have", "has", "had", "do", "does", "did", "will", "would", "should",
        "can", "could", "may", "might", "must", "shall",
        "my", "your", "his", "her", "its", "our", "their",
        "this", "that", "these", "those", "it", "they", "we", "you",
        "he", "she", "him", "her", "me", "us", "them",
        "what", "which", "who", "when", "where", "why", "how",
        "all", "each", "every", "both", "few", "more", "most", "other",
        "some", "such", "no", "not", "only", "own", "same", "so",
        "than", "too", "very", "just", "now", "then", "there", "here"
    ]
    
    return commonWords.contains(word.lowercased())
}

let processedText = preprocessText(text)
let utterance = AVSpeechUtterance(string: processedText)

// Ensure we get the highest quality Zoe voice
// Quality 3 = Premium (best), Quality 2 = Enhanced, Quality 1 = Default
let allZoeVoices = AVSpeechSynthesisVoice.speechVoices()
    .filter { $0.language == "en-US" && $0.name.contains("Zoe") }
    .sorted { $0.quality.rawValue > $1.quality.rawValue }

if let bestVoice = allZoeVoices.first {
    utterance.voice = bestVoice
    // Ensure we got premium (quality 3)
    if bestVoice.quality.rawValue < 3 {
        fputs("Warning: Premium Zoe not available, using quality \(bestVoice.quality.rawValue)\n", stderr)
    }
} else {
    fputs("Error: No Zoe voice found\n", stderr)
    exit(1)
}

utterance.rate = emotion.rate
utterance.pitchMultiplier = emotion.pitch
utterance.volume = emotion.volume
utterance.preUtteranceDelay = 0.0
utterance.postUtteranceDelay = 0.0

synth.speak(utterance)

// Keep process alive until speech finishes
while !delegate.finished {
    RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
}