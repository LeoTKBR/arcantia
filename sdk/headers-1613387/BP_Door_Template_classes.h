// BlueprintGeneratedClass BP_Door_Template.BP_Door_Template_C
// Size: 0x54c (Inherited: 0x538)
struct ABP_Door_Template_C : APadlockDoor {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x538(0x08)
	enum class EEnvironment environment; // 0x540(0x01)
	char pad_541[0x3]; // 0x541(0x03)
	struct FRandomStream Random Seed; // 0x544(0x08)

	void UserConstructionScript(); // Function BP_Door_Template.BP_Door_Template_C.UserConstructionScript // (Event|Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_Door_Template(int32_t EntryPoint); // Function BP_Door_Template.BP_Door_Template_C.ExecuteUbergraph_BP_Door_Template // (Final|UbergraphFunction) // @ game+0x3c2e300
};

