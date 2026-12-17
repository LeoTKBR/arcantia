// ScriptStruct PhoenixUGC.DataTableExtension
// Size: 0x10 (Inherited: 0x0)
struct FDataTableExtension {
	struct UDataTable* AdditionalData; // 0x0(0x08)
	struct UDataTable* TableToAddTo; // 0x8(0x08)
};

// Enum PhoenixUGC.ERemovableCharacterPieceSlots
enum class ERemovableCharacterPieceSlots : uint8 {
	None = 0,
	Hair = 1,
	Beard = 2,
	Hat = 3,
	Upper = 4,
	Lower = 5,
	Socks = 6,
	Shoes = 7,
	Robe = 8,
	Scarf = 9,
	Ring = 10,
	Gloves = 11,
	Mask = 12,
	Glasses = 13,
	ERemovableCharacterPieceSlots_MAX = 14
};

// ScriptStruct PhoenixUGC.RemovableCharacterPieceSlotsMask
// Size: 0x4 (Inherited: 0x0)
struct FRemovableCharacterPieceSlotsMask {
	int32_t BitMask; // 0x0(0x04)
};

// ScriptStruct PhoenixUGC.UGCPackage
// Size: 0x80 (Inherited: 0x0)
struct FUGCPackage {
	struct FString Name; // 0x0(0x10)
	struct FString ContentDir; // 0x10(0x10)
	struct FString PackagePath; // 0x20(0x10)
	struct FString BaseDir; // 0x30(0x10)
	struct FString EngineVersion; // 0x40(0x10)
	struct FString Author; // 0x50(0x10)
	struct FString Description; // 0x60(0x10)
	int64_t modId; // 0x70(0x08)
	int32_t Version; // 0x78(0x04)
	char pad_7C[0x4]; // 0x7c(0x04)
};

