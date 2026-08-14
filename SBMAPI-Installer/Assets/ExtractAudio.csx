using System;
using System.IO;
using UndertaleModLib.Models;

// 1. Get the directory where data.win is located
string gameDir = Path.GetDirectoryName(FilePath);
string musicDir = Path.Combine(gameDir, "music");

// 2. Ensure music/ folder exists
if (!Directory.Exists(musicDir))
{
    Directory.CreateDirectory(musicDir);
}

ScriptMessage("Extracting audio files to: " + musicDir);

int extractedCount = 0;

// 3. Specific audio tracks to harvest from the unmodded game
string[] targetSounds = new string[] {
    "hit1.ogg",
    "hit2.ogg",
    "hit3.ogg",
    "hit4.ogg",
    "hit5.ogg",
    "hit6.ogg",
    "hit7.ogg",
    "hit8.ogg",
    "hit9.ogg"
};

// 4. Extract raw audio data streams from data.win
foreach (string soundName in targetSounds)
{
    UndertaleSound sound = Data.Sounds.ByName(soundName);
    
    if (sound != null && sound.AudioFile != null && sound.AudioFile.Data != null)
    {
        // Save as .ogg file into /music directory
        string outputPath = Path.Combine(musicDir, soundName + ".ogg");
        
        File.WriteAllBytes(outputPath, sound.AudioFile.Data);
        extractedCount++;
    }
}

ScriptMessage($"Audio Harvesting Complete! Extracted {extractedCount} audio tracks.");