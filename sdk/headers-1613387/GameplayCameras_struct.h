// Enum GameplayCameras.EInitialOscillatorOffset
enum class EInitialOscillatorOffset : uint8 {
	EOO_OffsetRandom = 0,
	EOO_OffsetZero = 1,
	EOO_MAX = 2
};

// Enum GameplayCameras.EInitialWaveOscillatorOffsetType
enum class EInitialWaveOscillatorOffsetType : uint8 {
	Random = 0,
	Zero = 1,
	EInitialWaveOscillatorOffsetType_MAX = 2
};

// Enum GameplayCameras.EOscillatorWaveform
enum class EOscillatorWaveform : uint8 {
	SineWave = 0,
	PerlinNoise = 1,
	EOscillatorWaveform_MAX = 2
};

// ScriptStruct GameplayCameras.FOscillator
// Size: 0xc (Inherited: 0x0)
struct FFOscillator {
	float Amplitude; // 0x0(0x04)
	float Frequency; // 0x4(0x04)
	enum class EInitialOscillatorOffset InitialOffset; // 0x8(0x01)
	enum class EOscillatorWaveform Waveform; // 0x9(0x01)
	char pad_A[0x2]; // 0xa(0x02)
};

// ScriptStruct GameplayCameras.PerlinNoiseShaker
// Size: 0x8 (Inherited: 0x0)
struct FPerlinNoiseShaker {
	float Amplitude; // 0x0(0x04)
	float Frequency; // 0x4(0x04)
};

// ScriptStruct GameplayCameras.ROscillator
// Size: 0x24 (Inherited: 0x0)
struct FROscillator {
	struct FFOscillator Pitch; // 0x0(0x0c)
	struct FFOscillator Yaw; // 0xc(0x0c)
	struct FFOscillator Roll; // 0x18(0x0c)
};

// ScriptStruct GameplayCameras.VOscillator
// Size: 0x24 (Inherited: 0x0)
struct FVOscillator {
	struct FFOscillator X; // 0x0(0x0c)
	struct FFOscillator Y; // 0xc(0x0c)
	struct FFOscillator Z; // 0x18(0x0c)
};

// ScriptStruct GameplayCameras.WaveOscillator
// Size: 0xc (Inherited: 0x0)
struct FWaveOscillator {
	float Amplitude; // 0x0(0x04)
	float Frequency; // 0x4(0x04)
	enum class EInitialWaveOscillatorOffsetType InitialOffsetType; // 0x8(0x01)
	char pad_9[0x3]; // 0x9(0x03)
};

