// ScriptStruct ModSupport.DungeonName
// Size: 0x10 (Inherited: 0x0)
struct FDungeonName {
	struct FName DungeonName; // 0x0(0x08)
	struct UDataTable* DataTable; // 0x8(0x08)
};

// Enum ModSupport.EApplyModsResult
enum class EApplyModsResult : uint8 {
	OK = 0,
	Error_InstalledVersionNotFound = 1,
	Error_StagedVersionNotFound = 2,
	Error_ModStageFailed = 3,
	Error_ModUnstageFailed = 4,
	Error_ModConfigInvalid = 5,
	Error_RemoveExternalModFailed = 6,
	EApplyModsResult_MAX = 7
};

// ScriptStruct ModSupport.ModDetails
// Size: 0x50 (Inherited: 0x0)
struct FModDetails {
	struct FString Name; // 0x0(0x10)
	int64_t ID; // 0x10(0x08)
	struct FString CategoryName; // 0x18(0x10)
	int64_t categoryId; // 0x28(0x08)
	struct FString AuthorName; // 0x30(0x10)
	int64_t authorId; // 0x40(0x08)
	bool isFeatured; // 0x48(0x01)
	char pad_49[0x7]; // 0x49(0x07)
};

// ScriptStruct ModSupport.UIModConfig
// Size: 0x10 (Inherited: 0x0)
struct FUIModConfig {
	int64_t modId; // 0x0(0x08)
	bool bStaged; // 0x8(0x01)
	char pad_9[0x3]; // 0x9(0x03)
	int32_t Order; // 0xc(0x04)
};

