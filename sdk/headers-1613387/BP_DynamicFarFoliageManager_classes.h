// BlueprintGeneratedClass BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C
// Size: 0x3f0 (Inherited: 0x3a8)
struct ABP_DynamicFarFoliageManager_C : ADynamicFarFoliageManager {
	struct USceneComponent* DefaultSceneRoot; // 0x3a8(0x08)
	int32_t BaseIndex; // 0x3b0(0x04)
	char pad_3B4[0x4]; // 0x3b4(0x04)
	struct TArray<int32_t> AdditionalIndexes; // 0x3b8(0x10)
	struct TSoftObjectPtr<AActor> SetupHelper; // 0x3c8(0x28)

	void FindMatchingComp(struct UStaticMesh* StaticMesh, struct TArray<struct UFoliageInstancedStaticMeshComponent*>& HostComponents, bool& Success, struct UFoliageInstancedStaticMeshComponent*& Component); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.FindMatchingComp // (Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void PopulateCoastComponents(); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.PopulateCoastComponents // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void ProbeFoliageActor(); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.ProbeFoliageActor // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void FindNextEmptyMatchingIndex(struct UObject* Helper, int32_t TypeIndex, int32_t& AvilableIndex); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.FindNextEmptyMatchingIndex // (Public|HasOutParms|HasDefaults|BlueprintCallable|BlueprintEvent|BlueprintPure) // @ game+0x3c2e300
	void GetHostFoliageActorAndCompsOrganized(); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.GetHostFoliageActorAndCompsOrganized // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void LogHostCompMesh(); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.LogHostCompMesh // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void UpdateTotal(); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.UpdateTotal // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void MergeFliageData(); // Function BP_DynamicFarFoliageManager.BP_DynamicFarFoliageManager_C.MergeFliageData // (Public|HasDefaults|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
};

