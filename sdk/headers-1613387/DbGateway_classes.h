// Class DbGateway.DbDynamicTableConnector_Interface
// Size: 0x28 (Inherited: 0x28)
struct UDbDynamicTableConnector_Interface : UInterface {
};

// Class DbGateway.DbGateway
// Size: 0x148 (Inherited: 0x28)
struct UDbGateway : UObject {
	char pad_28[0x120]; // 0x28(0x120)

	bool DbWriteMiscSaveDataItem(struct FString InOwner, struct FString InName, struct FString InValue, bool InBackupNow); // Function DbGateway.DbGateway.DbWriteMiscSaveDataItem // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5fb4c00
	bool DbRemoveMiscSaveDataItem(struct FString InOwner, struct FString InName, struct FString InCallerName); // Function DbGateway.DbGateway.DbRemoveMiscSaveDataItem // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5fb4ab0
	bool DbRemoveAllMiscSaveDataItems(struct FString InOwner, struct FString InCallerName); // Function DbGateway.DbGateway.DbRemoveAllMiscSaveDataItems // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5fb49c0
	bool DbReloadDynDB(); // Function DbGateway.DbGateway.DbReloadDynDB // (Final|Native|Static|Private) // @ game+0x5fb4990
	bool DbReadMiscSaveDataItem(struct FString InOwner, struct FString InName, struct FString& OutValue); // Function DbGateway.DbGateway.DbReadMiscSaveDataItem // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5fb4830
	bool DbReadMiscSaveDataForOwner(struct FString InOwner, struct FSQLiteQueryResult& OutQueryResults); // Function DbGateway.DbGateway.DbReadMiscSaveDataForOwner // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5fb46a0
	bool DbQuerySingleColumnStrings(struct FString InQuery, struct TArray<struct FString>& OutQueryResults); // Function DbGateway.DbGateway.DbQuerySingleColumnStrings // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5fb4570
	bool DbQueryMap(struct FString InQuery, struct FSQLiteQueryResultMap& OutQueryResults, bool inIgnoreDUPs); // Function DbGateway.DbGateway.DbQueryMap // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5fb43c0
	bool DbQuery(struct FString InQuery, struct FSQLiteQueryResult& OutQueryResults); // Function DbGateway.DbGateway.DbQuery // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5fb4230
	bool DbPutDynDBImage(struct TArray<char>& RawDbImage); // Function DbGateway.DbGateway.DbPutDynDBImage // (Final|Native|Static|Public|HasOutParms) // @ game+0x5fb4180
	bool DbOperate(struct FString InTransaction, bool InBackupNow); // Function DbGateway.DbGateway.DbOperate // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5fb40a0
	bool DbGetDynDBImage(struct TArray<char>& RawDbImage); // Function DbGateway.DbGateway.DbGetDynDBImage // (Final|Native|Static|Public|HasOutParms) // @ game+0x5fb3ff0
	bool DbEditorQueryMap(struct FString InQuery, struct FSQLiteQueryResultMap& OutQueryResults, bool inIgnoreDUPs); // Function DbGateway.DbGateway.DbEditorQueryMap // (Final|Native|Static|Private|HasOutParms|BlueprintCallable) // @ game+0x5fb3e40
	bool DbEditorQuery(struct FString InQuery, struct FSQLiteQueryResult& OutQueryResults); // Function DbGateway.DbGateway.DbEditorQuery // (Final|Native|Static|Private|HasOutParms|BlueprintCallable) // @ game+0x5fb3cb0
	bool DbEditorOperate(struct FString InTransaction, int32_t& outNumRowsChanged, struct FString inTableName); // Function DbGateway.DbGateway.DbEditorOperate // (Final|Native|Static|Private|HasOutParms|BlueprintCallable) // @ game+0x5fb3b60
};

