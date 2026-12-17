// BlueprintGeneratedClass BP_Ghost.BP_Ghost_C
// Size: 0x274c (Inherited: 0x2720)
struct ABP_Ghost_C : ABP_Student_C {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x2720(0x08)
	struct UAkComponent* Ak_BP_Ghost; // 0x2728(0x08)
	float BobbingAlphaMultiplier; // 0x2730(0x04)
	float BobbingPlayRateMultiplier; // 0x2734(0x04)
	struct FName SimulateBelow1; // 0x2738(0x08)
	struct FName SimulateBelow2; // 0x2740(0x08)
	float PhysicsBlendWeight; // 0x2748(0x04)

	void ReceiveBeginPlay(); // Function BP_Ghost.BP_Ghost_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveEndPlay(enum class EEndPlayReason EndPlayReason); // Function BP_Ghost.BP_Ghost_C.ReceiveEndPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_Ghost(int32_t EntryPoint); // Function BP_Ghost.BP_Ghost_C.ExecuteUbergraph_BP_Ghost // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
};

