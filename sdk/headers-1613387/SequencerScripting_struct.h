// Enum SequencerScripting.ESequenceTimeUnit
enum class ESequenceTimeUnit : uint8 {
	DisplayRate = 0,
	TickResolution = 1,
	ESequenceTimeUnit_MAX = 2
};

// ScriptStruct SequencerScripting.SequencerBindingProxy
// Size: 0x18 (Inherited: 0x0)
struct FSequencerBindingProxy {
	struct FGuid BindingID; // 0x0(0x10)
	struct UMovieSceneSequence* Sequence; // 0x10(0x08)
};

// ScriptStruct SequencerScripting.SequencerScriptingRange
// Size: 0x14 (Inherited: 0x0)
struct FSequencerScriptingRange {
	char bHasStart : 1; // 0x0(0x01)
	char bHasEnd : 1; // 0x0(0x01)
	char pad_0_2 : 6; // 0x0(0x01)
	char pad_1[0x3]; // 0x1(0x03)
	int32_t InclusiveStart; // 0x4(0x04)
	int32_t ExclusiveEnd; // 0x8(0x04)
	struct FFrameRate InternalRate; // 0xc(0x08)
};

