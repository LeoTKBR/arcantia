// BlueprintGeneratedClass BP_AccioImpact.BP_AccioImpact_C
// Size: 0xf0 (Inherited: 0xd0)
struct UBP_AccioImpact_C : USpellImpactComponent {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0xd0(0x08)
	float AccioForce; // 0xd8(0x04)
	char pad_DC[0x4]; // 0xdc(0x04)
	struct TArray<struct ABP_Shell_Accio_C*> ShellActor; // 0xe0(0x10)

	void ReceiveBeginPlay(); // Function BP_AccioImpact.BP_AccioImpact_C.ReceiveBeginPlay // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveEndPlay(enum class EEndPlayReason EndPlayReason); // Function BP_AccioImpact.BP_AccioImpact_C.ReceiveEndPlay // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_AccioImpact(int32_t EntryPoint); // Function BP_AccioImpact.BP_AccioImpact_C.ExecuteUbergraph_BP_AccioImpact // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

