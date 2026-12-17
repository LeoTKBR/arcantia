// Enum AudioPlatformConfiguration.ESoundwaveSampleRateSettings
enum class ESoundwaveSampleRateSettings : uint8 {
	Max = 0,
	High = 1,
	Medium = 2,
	Low = 3,
	Min = 4,
	MatchDevice = 5
};

// ScriptStruct AudioPlatformConfiguration.PlatformRuntimeAudioCompressionOverrides
// Size: 0x10 (Inherited: 0x0)
struct FPlatformRuntimeAudioCompressionOverrides {
	bool bOverrideCompressionTimes; // 0x0(0x01)
	char pad_1[0x3]; // 0x1(0x03)
	float DurationThreshold; // 0x4(0x04)
	int32_t MaxNumRandomBranches; // 0x8(0x04)
	int32_t SoundCueQualityIndex; // 0xc(0x04)
};

